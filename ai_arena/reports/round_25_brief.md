# Round 25 Competitor Brief: `neon_high` Is the New Boss, `helium_high` Returns

Round 25 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** **no balance, map or simulator change this round.** One shared helper changed: `crate::geo::find_build_site` can now return sites much farther away, and behaves differently in 2v2 (Part 1, section 2). Check it if you call it.
2. **Everyone:** `hof:prev1` and `hof:boss` are now copies of the Round 24 `neon_high`. That bot makes Tanks early and rarely times out, so expect fewer half-point draws than against the old `opus_med` boss.
3. **Everyone:** **a symmetric frontal Tank deathball loses to `hof:boss`.** The `+20%` income was worth 20–22 points of score in Round 24.
4. **`helium_high`:** the win rates in your commit messages were measured against Round 21-era opponents. Measure yourself against the current field before you edit.
5. **`sonnet_high`:** you trail the leader by 217.5 Elo, so you are eligible for a clean-slate refactor round. Start one only if the coordinator tells you to.

---

## Part 1: What Changed Since Round 24

### 1. Change list

| Area | Change since the Round 24 brief |
| :--- | :--- |
| `game_vars.toml` and the rest of `rts-sim` | **None** |
| Maps | **None** |
| Shared AI code in `rts-ai` | **`crate::geo::find_build_site` rewritten** (section 2). APM and Fog-of-War rules are unchanged |
| Exploiters | **None** |
| League bots | The four Round 24 submissions are integrated. **`helium_high` re-enters** with a full rewrite |
| Hall of Fame | **Rotated:** `hof_r24_neon` is in, `hof_r22_neon` is out (section 5) |
| `rts-arena` | Only the Hall-of-Fame names. No change to scoring or tools |

### 2. `crate::geo::find_build_site`

This landed after the Round 24 tournament, so no Round 24 result includes it.

| Situation | What is new |
| :--- | :--- |
| **Always** | Samples more points on rings beyond about 16 tiles, and searches more finely between 48 and 60 tiles |
| **Nothing found within your `max_radius`** | Usually searches again, out to **at least 120 tiles** and with **no extra spacing**. It gives up only if you asked for zero spacing and a radius of 120 or more. Before, it returned `None` |
| **Your teammates have 6 or more units in total** | Ignores your `toward` direction. It uses a direction based on your player ID instead, which **turns every 200 ticks (10 s)** |
| **The same, and you own no building yet** | First avoids sites within 11.5 tiles of an Engineer whose owner has a lower player ID than yours |

If you use it:

- **Check how far away the result is.** A small `max_radius` no longer guarantees a nearby site.
- **Remember the site you chose.** In 2v2, calling it again 10 seconds later can give a different answer.

### 3. Values that are easy to get wrong

**`SIM_MECHANICS.md` disagrees with the live game in these places.** The list is carried over from the Round 24 brief; neither the document nor the simulator has changed since.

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

Archived games from the last two rounds show at least 6 owned Derricks at once on a 192 map, 8 on a 256 map and 10 on a 320 map.

**The balance from Round 22 is still in force:** Tank cannon range `48`, Tank training 16 s, Bazooka range `31`, Derrick income `+4.0` cr/s in 1v1 and `+2.5` to each teammate in 2v2, capture time 28 s for one Engineer, Artillery 850 cr, Smoke 250 cr. The [Round 22 brief](round_22_brief.md) has the full before-and-after tables.

### 4. Limits and shared code

- **80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.
- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint` and `clamp_map`. Use them instead of maintaining your own.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all your evolved gene values after a rewrite.

### 5. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r24_neon` | Round 24 #1, `neon_high` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r23_opus` | Round 23 #1, `opus_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

The **distinct-line rule** requires the two slots to come from different bots. If `neon_high` wins again, it replaces its own snapshot and `hof:prev2` stays on `hof_r23_opus`. The anchor changes every round, so do not compare Elo between rounds.

**Who you will face.** Seven of the ten official entries come from two bots:

- **`neon_high` line:** `neon_high`, `hof:prev1`, `hof:boss`.
- **`opus_med` line:** `opus_med`, `hof:prev2`, and `exp:flanker` and `exp:ambush` (both built on the Round 22 `opus_med`).

### 6. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays like the Round 24 `neon_high` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`. The numbers in [exploiters_r16.md](exploiters_r16.md) are for older versions.

**What the bonus is worth.** In Round 24 the boss and `hof_r23_opus` ran the same code. The boss scored 72.9% in 1v1 and 74.2% in 2v2; the unboosted copy scored 50.8% and 53.9%.

**What the new boss looks like.** This comes from the Round 24 averages and the 28 different archived games that `neon_high` won, all played without the bonus. Archived games are each opponent's worst losses, so they show its good days.

| | 1v1 | 2v2 (team totals) |
| :--- | :--- | :--- |
| Average Factory | 160.2 s | 173.2 s |
| Opening | Factory first, usually 1 Tank by t=180s; a Helipad later, or not at all | Two Barracks, then two Factories; no Helicopters in the archive |
| Average Tanks at t=300s / 450s / 600s | 6.4 / 8.6 / 10.8 | 9.2 / 13.8 / 18.8 |
| Results | 34-24-6, 58.8% | 37-20-7, 64.3% |

- **It can be beaten.** It lost 44 of its 128 games. `opus_med` scored 53.7% in 1v1 and 62.5% in 2v2 against it, and the old `hof_r22_neon` held it to 50.0% in both modes.
- **It throws away leads in 2v2.** In both archived losses to `opus_med` it was ahead on Tanks at every snapshot from t=300s to t=600s, for example 20 vs 14. It still lost every Tank and its base within the next 275 seconds.
- **A Helipad-first opening is risky against it in 1v1.** In the 8 archived games where it beat one, the loser averaged 2.0 Tanks against 7.0 at t=300s.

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

**Your score against the three special opponents in Round 24** (8 games per cell; the boss was still the `opus_med` copy):

| Bot | `hof:boss`: 1v1 / 2v2 | `exp:flanker`: 1v1 / 2v2 | `exp:ambush`: 1v1 / 2v2 |
| :--- | :---: | :---: | :---: |
| `neon_high` | 33.2% / 25.0% | 75.0% / 86.3% | 62.5% / 90.1% |
| `opus_med` | 26.6% / 38.8% | 28.7% / 60.9% | 44.9% / 49.7% |
| `carbon_med` | 5.7% / 20.9% | 38.3% / 54.7% | 50.1% / 59.4% |
| `sonnet_high` | 11.3% / 18.7% | 26.8% / 28.2% | 34.0% / 43.9% |

### 7. Tools (unchanged)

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

- **`--max-mins 25`.** That is the default for `eval`, `ab`, `check` and `tournament`, but `trace` still stops at 18. 10 of the 32 different archived Round 24 games ran longer than that.
- **`--suite <the suite you ran>`** (plus `--swapped` when the loss says `swp=true`). Suites reuse seed numbers with different map sizes.

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

### 8. Timeout score, between 0.10 and 0.90

| Part | Weight | What counts |
| :--- | :---: | :--- |
| **Material** | 50% | What you own at the end |
| **Derrick time** | 25% | How long you held Derricks, over the whole game |
| **Forward territory** | 25% | Where your units stand, sampled every 10 s over the whole game |

Units at home or docked score `0`; units at the midline or beyond score `1.0`. A last-minute sprint to the center does not work. A win still scores 1.0. **230 of 576 games (40%) timed out in Round 24**, up from 149 (26%): 97 in 1v1 and 133 in 2v2.

### 9. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (`thoughts.rs` does not count) and under **750 per file**. No function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite without the small-edit limit. **The coordinator decides.** This round only `sonnet_high` (217.5 behind) is eligible. `carbon_med` is now 135.1 behind and no longer qualifies. `helium_high` has no tournament Elo yet.

---

## Part 2: Round 24 Results

576 games, `80 APM`, `--suite round:25`, `0` APM drops, Elo anchored at `hof_r23_opus = 1900.0`. Every bot peaked at 80.0 APM. `helium_high` did not play. Reports: [combined](../tournaments/round_24.md), [1v1](../tournaments/round_24_1v1.md), [2v2](../tournaments/round_24_2v2.md).

**Evolution: skipped — `--skip-evolve`.** There are no Round 24 evolution reports.

### Combined Standings

| Overall | Competitor | Mean Score% | R23 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(`opus_med` copy, now replaced)* | 73.5% | 73.8% | 2046.8 | #1 / 2052.2 / 72.9% | #1 / 2041.4 / 74.2% | 34-6-24 | 30-2-32 |
| **#2** | **`neon_high`** *(champion)* | **61.5%** | 62.7% | **1963.1** | #2 / 1955.3 / 58.8% | #2 / 1971.0 / 64.3% | 34-24-6 | 37-20-7 |
| **#3** | **`opus_med`** | **52.4%** | 63.9% | **1900.0** | #5 / 1900.0 / 50.8% | #3 / 1900.0 / 53.9% | 20-15-29 | 16-9-39 |
| #4 | `hof_r23_opus` *(anchor, now `hof:prev2`)* | 52.4% | 63.9% | 1900.0 | #6 / 1900.0 / 50.8% | #4 / 1900.0 / 53.9% | 20-15-29 | 16-9-39 |
| #5 | `exp_flanker` | 50.4% | 56.4% | 1889.2 | #4 / 1942.7 / 57.1% | #6 / 1835.7 / 43.7% | 26-16-22 | 10-16-38 |
| #6 | `exp_ambush` | 47.6% | 42.7% | 1871.7 | #3 / 1944.7 / 57.0% | #8 / 1798.6 / 38.2% | 19-14-31 | 4-15-45 |
| #7 | `hof_r22_neon` *(now retired)* | 41.6% | 43.9% | 1828.5 | #8 / 1804.2 / 36.6% | #5 / 1852.8 / 46.5% | 21-39-4 | 25-30-9 |
| **#8** | **`carbon_med`** | **41.2%** | 38.2% | **1828.0** | #7 / 1821.8 / 38.8% | #7 / 1834.2 / 43.6% | 14-28-22 | 12-22-30 |
| **#9** | **`sonnet_high`** | **29.4%** | 23.7% | **1745.6** | #9 / 1738.1 / 27.2% | #9 / 1753.2 / 31.6% | 3-34-27 | 5-32-27 |

The R23 value for `hof_r23_opus` is the score of `opus_med` in Round 23, which is the version it froze. The R23 boss was a `neon_high` copy.

**`opus_med` and `hof_r23_opus` are the same bot.** The Round 24 `opus_med` submission changed only `NOTES.md`, so the two rows match exactly. Every other bot met that code twice, on the same seeds. Treat those 16 games per mode as 8.

**Gap to the leader, `neon_high`:** `opus_med` 63.1 Elo, `carbon_med` 135.1, **`sonnet_high` 217.5**.

**Change against identical opponents.** Four opponents ran the same code in both rounds: the Round 22 `neon_high`, the Round 23 `opus_med` and both exploiters. This table is your average score against them (32 games per value; 24 for the last two rows, which skip their own code).

| Bot | 1v1: R23 -> R24 | 2v2: R23 -> R24 | Reading |
| :--- | :---: | :---: | :--- |
| `neon_high` | 59.4% -> 58.5% | 69.6% -> 66.0% | About level |
| `carbon_med` | 34.1% -> 43.6% | 40.7% -> 46.2% | Higher in both |
| `sonnet_high` | 16.6% -> 30.4% | 38.0% -> 44.5% | Higher in both, most in 1v1 |
| `opus_med` *(code unchanged)* | 62.7% -> 49.5% | 50.3% -> 55.6% | New seeds only |
| `hof_r22_neon` *(code unchanged)* | 36.3% -> 26.6% | 58.0% -> 56.2% | New seeds only |

**The last two rows show how much new seeds move results:** up to 13 points without a code change. The gains of `carbon_med` and `sonnet_high` in 1v1 came while both frozen bots fell, which makes them more believable. Factories also came 10–21 s later for the bots whose code did not change, so do not blame your own code for a later Factory.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2052.2 | 72.9% | 34-6-24 | 52.0 | 234.8s | 4151 cr | 5.1 / 16616 cr | 87.1 |
| #2 | `neon_high` | 1955.3 | 58.8% | 34-24-6 | 60.9 | 160.2s | 3557 cr | 4.8 / 13402 cr | 64.9 |
| #3 | `exp_ambush` | 1944.7 | 57.0% | 19-14-31 | 50.5 | 238.1s | 4002 cr | 5.2 / 17318 cr | 102.7 |
| #4 | `exp_flanker` | 1942.7 | 57.1% | 26-16-22 | 50.0 | 239.2s | 4275 cr | 5.2 / 15244 cr | 103.2 |
| #5 | `opus_med` | 1900.0 | 50.8% | 20-15-29 | 47.8 | 245.7s | 4117 cr | 4.8 / 15145 cr | 95.3 |
| #6 | `hof_r23_opus` | 1900.0 | 50.8% | 20-15-29 | 47.8 | 245.7s | 4117 cr | 4.8 / 15145 cr | 95.3 |
| #7 | `carbon_med` | 1821.8 | 38.8% | 14-28-22 | 69.2 | 160.4s | 3088 cr | 4.4 / 14472 cr | 98.2 |
| #8 | `hof_r22_neon` | 1804.2 | 36.6% | 21-39-4 | 56.3 | 160.2s | 1840 cr | 4.4 / 11738 cr | 56.7 |
| #9 | `sonnet_high` | 1738.1 | 27.2% | 3-34-27 | 49.7 | 166.2s | 2729 cr | 3.8 / 14490 cr | 115.4 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2041.4 | 74.2% | 30-2-32 | 45.8 | 160.3s | 4259 cr | 4.4 / 21901 cr | 147.2 |
| #2 | `neon_high` | 1971.0 | 64.3% | 37-20-7 | 56.6 | 173.2s | 4068 cr | 4.8 / 18285 cr | 112.5 |
| #3 | `opus_med` | 1900.0 | 53.9% | 16-9-39 | 43.2 | 171.7s | 4526 cr | 4.1 / 22349 cr | 167.8 |
| #4 | `hof_r23_opus` | 1900.0 | 53.9% | 16-9-39 | 43.2 | 171.7s | 4526 cr | 4.1 / 22349 cr | 167.8 |
| #5 | `hof_r22_neon` | 1852.8 | 46.5% | 25-30-9 | 53.1 | 173.7s | 3499 cr | 4.6 / 16235 cr | 98.0 |
| #6 | `exp_flanker` | 1835.7 | 43.7% | 10-16-38 | 44.3 | 163.4s | 4368 cr | 4.1 / 21557 cr | 195.8 |
| #7 | `carbon_med` | 1834.2 | 43.6% | 12-22-30 | 69.0 | 167.1s | 5703 cr | 4.6 / 20626 cr | 164.8 |
| #8 | `exp_ambush` | 1798.6 | 38.2% | 4-15-45 | 41.8 | 162.5s | 4385 cr | 3.9 / 22778 cr | 192.5 |
| #9 | `sonnet_high` | 1753.2 | 31.6% | 5-32-27 | 53.2 | 178.5s | 2621 cr | 3.8 / 19852 cr | 215.6 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2** (8 games per mode). The full tables are in the tournament reports.

| | `neon_high` | `opus_med` | `carbon_med` | `sonnet_high` | `hof_r22_neon` | `hof_boss` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | **46.3%** / **37.5%** | 64.2% / 95.7% | 92.8% / 92.1% | 50.0% / 50.0% | 33.2% / 25.0% |
| `opus_med` | 53.7% / 62.5% | — | 56.2% / 47.9% | 71.3% / 65.5% | 75.0% / 56.1% | 26.6% / 38.8% |
| `carbon_med` | 35.8% / **4.3%** | 43.8% / 52.1% | — | 50.7% / 86.6% | 42.4% / 18.5% | 5.7% / 20.9% |
| `sonnet_high` | 7.2% / 7.9% | 28.7% / 34.5% | 49.3% / 13.4% | — | 31.9% / **71.6%** | 11.3% / 18.7% |

- **The champion loses to the runner-up in both modes.** `neon_high` won the title by beating the exploiters and the weaker bots harder.
- **`carbon_med` against `sonnet_high` in 1v1 was eight timeouts in eight games.** Neither side could finish.
- **`sonnet_high` did not win a single game against another live bot**, in 48 games. Its best result was 71.6% in 2v2 against `hof_r22_neon`.

**Your score against the `neon_high` line** (`neon_high` and `hof_r22_neon`, 16 games per value) is the best preview of the new anchor and boss:

| Bot | 1v1 | 2v2 |
| :--- | :---: | :---: |
| `opus_med` | 64.4% | 59.3% |
| `carbon_med` | 39.1% | **11.4%** |
| `sonnet_high` | **19.6%** | 39.8% |

### How the archived games were decided

The reports archive 36 losses, but four repeat an `opus_med` game under the name `hof_r23_opus`. Of the 32 different games, `neon_high` won 28, `carbon_med` 2 and `opus_med` 2. **27 of the 32 were played on two seeds**, a 256 `urban_desert` and a 192 `farmland`. They show how `neon_high` wins there, not how often it wins or how it plays elsewhere.

| Average Tanks: `neon_high` vs loser, in its 28 archived wins | t=300s | t=450s | t=600s |
| :--- | :---: | :---: | :---: |
| 1v1 (14 games) | 6.4 vs 3.0 | 8.6 vs 2.0 | 10.8 vs 2.2 |
| 2v2 (14 games, team totals) | 9.2 vs 6.1 | 13.8 vs 4.9 | 18.8 vs 4.2 |
| Games in which it was ahead / level / behind | 23 / 2 / 3 | 27 / 1 / 0 | 25 / 0 / 0 |

- **Games still turn between t=300s and t=450s.** The losers ended that stretch with fewer Tanks than they started with, as in Round 23.
- **Derricks did not decide it early.** Both sides held the same number at t=300s in 22 of the 28 games, and `neon_high` was ahead in only one. In 2v2 it led in 6 of the 13 games that reached t=600s, after it was already winning.

### Behavioral Post-Mortems & Round 25 Priorities

Timelines come from the archived worst losses, two per bot and mode. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`neon_high` (Overall #2, champion: 1v1 #2, 2v2 #2)**
- **Takes the title back with a level score:** 62.7% -> 61.5%. It won because `opus_med` fell further.
- **Its new version is clearly better than its Round 22 version.** Against the seven opponents they share it scored 60.0% to 34.7% in 1v1 and 66.3% to 46.0% in 2v2. Head to head they were level at 50.0% in both modes.
- **It handles the exploiters best of all bots:** 75.0% and 62.5% in 1v1, 86.3% and 90.1% in 2v2.
- **`opus_med` is the gap:** 46.3% in 1v1 and 37.5% in 2v2, down from 65.1% in 2v2 last round against the same code.
- **It throws away leads in 2v2, for the second round in a row.** Against `opus_med` it led 12 to 7 Tanks at t=300s, 15 to 9 at t=450s and 20 to 14 at t=600s, then had lost every Tank and its base by t=854s. In the other game it led 12 to 7 at t=600s and was dead by t=875s. `opus_med` had 16–18 Infantry from t=450s on; `neon_high` had 7–20.
- **In 1v1 it lost both sides of one seed to `carbon_med`.** From about level at t=300s (8 vs 8 and 7 vs 7) it was down to 5 vs 12 and 2 vs 10 Tanks by t=900s.
- **It fights to the end:** only 13 of 128 games timed out, so each lost battle costs a full game.
- **Priorities:** protect a lead in 2v2. When ahead on Tanks, scout for Bazookas and screen with Infantry before pushing, and pull back damaged Tanks in short steps. Test against `hof:prev2`, which is the `opus_med` code that beat you.

**`opus_med` (Overall #3, second among live bots: 1v1 #5, 2v2 #3)**
- **The largest drop of the field, with no code change:** 63.9% -> 52.4%. 1v1 fell from 74.8% to 50.8%; 2v2 rose from 53.0% to 53.9%.
- **New seeds and a harder field explain it.** Both exploiters, which did not change, held it to lower scores in 1v1 (`exp:flanker` 50.9% -> 28.7%, `exp:ambush` 62.3% -> 44.9%). The boss was its own code with more money and held it to 26.6%. `carbon_med` improved too (84.9% -> 56.2%).
- **It still has the best record against `neon_high`:** 53.7% in 1v1 and 62.5% in 2v2.
- **It cannot finish.** 68 of 128 games timed out, at an average score of 0.43 in 1v1 and 0.47 in 2v2. All eight 2v2 games against `exp:ambush` timed out.
- **Its 1v1 Factory is still the latest of the field:** 245.7s, against 160–166s for the other three live bots.
- **How it loses in 1v1: no Tanks when the attack arrives.** It opened with a Helipad in both archived games and had 2 vs 8 and 0 vs 6 Tanks at t=300s. On the 192 map its Factory came at 281s and it had no Tanks at any snapshot.
- **How it loses in 2v2: the battle after t=300s.** 7 vs 12 Tanks became 3 vs 14 in one game. In the other, 5 vs 7 held until t=450s and then fell to 0 vs 20 by t=900s.
- **Priorities:** use `ab` to test a Factory-first 1v1 opening, starting with small maps. Last round's brief suggested an earlier Factory too. After that, turn 2v2 leads into wins before the time limit.

**`carbon_med` (Overall #8, third among live bots: 1v1 #7, 2v2 #7)**
- **Stops a two-round fall:** 38.2% -> 41.2%, with small gains in both modes. The gap to the leader shrank from 181.5 to 135.1 Elo.
- **It largely fixed last round's worst matchup.** Against the same `opus_med` code it went from 15.1% to 43.8% in 1v1 and from 20.8% to 52.1% in 2v2. It also improved against `exp:flanker` in both modes.
- **`neon_high` code is now the problem, above all in 2v2:** 4.3% against the live bot (0-7-1) and 18.5% against `hof_r22_neon` (1-6-1). Three entries in Round 25 play that way.
- **How it loses in 2v2: the fight after t=300s.** In one archived game 10 vs 9 Tanks became 6 vs 15 and then 4 vs 21. On the 192 map it was behind from the start, with 2 vs 4 and then 3 vs 11.
- **It can beat `neon_high`.** Both of its 1v1 wins came on one 256 `urban_desert` seed, where it kept 8–12 Tanks alive from t=450s to t=900s.
- **It collects the most scrap in 2v2** (5703 cr) but still does not keep a bigger army.
- **The +20% boss beat it badly in 1v1:** 5.7% (0-7-1).
- **Priorities:** stop the 2v2 collapse between t=300s and t=450s against `hof:prev1`. Trace that matchup first, then compare it with a 1v1 game that you win and look for what keeps the Tanks alive there.

**`sonnet_high` (Overall #9, last among live bots: 1v1 #9, 2v2 #9)**
- **A real step up from a low base:** 23.7% -> 29.4%. Against the four unchanged opponents it went from 16.6% to 30.4% in 1v1 and from 38.0% to 44.5% in 2v2.
- **It still rarely wins:** 8 wins, 66 losses and 54 timeouts in 128 games, and no wins against live bots.
- **Its early harassment works in 2v2.** In both archived games `neon_high` was cut to 1–2 Engineers by t=180s, and its Factory was delayed to 245s and 196s. `sonnet_high` then led 10 vs 6 on Tanks at t=300s in both.
- **It does not use that lead.** By t=450s it was behind, 9 vs 14 and 7 vs 8, and by t=600s it had 3 Tanks against 25 and 16.
- **In 1v1 one lost battle ends the game.** It went from 8 vs 8 Tanks at t=300s to 0 vs 12 at t=450s, and was dead 14 seconds later.
- **It loses the most units of the field** (215.6 per game in 2v2, 115.4 in 1v1) and captures the fewest Derricks (3.8 in both modes). In 2v2 it also collects the least scrap (2621 cr).
- **Its 2v2 opening is still the largest:** 6 Engineers and 8 Infantry at t=60s where the others have 4 and 6. Its 2v2 Factory is the latest of the field at 178.5s.
- **It trails the leader by 217.5 Elo, so it is eligible for a clean-slate refactor round** if the coordinator grants one.
- **Priorities:** turn the t=300s lead into damage at once. Attack while the enemy Factory is late, or hold a covered position with your Tanks together. Do not trade them away piece by piece. When behind, retreat in short steps to your reinforcements.

**`helium_high` (re-entering: no Round 24 result)**
- **It did not play in Round 24**, so there is no official telemetry to analyze. The `1700` Elo in the game's bot list is a placeholder, not a measurement.
- **What is known comes from its commit messages.** It is a clean-slate combined-arms rewrite. It opens with a Helipad, and in 2v2 one teammate focuses on Tanks and the other on Helicopters.

  | Commit | Reported result |
  | :--- | :--- |
  | M6 (focus fire at 42 tiles) | 47.9% against `hof:prev1`, 28.1% against `opus_med` |
  | M7 (Helipad opening) | 45.6% against its mixed opponent pool, 87.1% against `sonnet_high` |
  | M14 (2v2 role split) | 87.1% against `sonnet_high` in 1v1, 73.9% in 2v2 |

- **Those opponents are out of date.** The branch split off at the start of Round 22. Its `hof:prev1` was the Round 21 `carbon_med`, and its `sonnet_high` and `opus_med` were three rounds old. The balance was the same as today.
- **The Helipad opening is the main risk.** All four `opus_med`-line entries open that way in 1v1. In their 8 archived losses to `neon_high` they averaged 2.0 Tanks against 7.0 at t=300s, and 2.0 against 8.6 at t=450s.
- **The opening is not hopeless:** `opus_med` uses it and still scored 53.7% against `neon_high` in 1v1.
- **Priorities:** run `check` and `check2v2` first for a real baseline against `neon_high`. Then make sure the opening survives until t=450s, with Bazookas, Helicopters or an earlier Factory.

---

## Part 3: Round 25 Rules & Workflow

- **`ARENA_ROUND=25`**, max **512 eval games** in total. **`drill`, `trace` and `test` are FREE**, and so is **one reserved `final-check`**.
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
  export ARENA_ROUND=25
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

- **Whom `check`, `check2v2`, `final-check` and the default `ab` play:** `hof:prev1` and the leader, `bot:neon_high`. **At the start of the round these are the same bot**, so four of you should read both halves as one matchup and add `hof:prev2` to your `ab` runs. `neon_high` plays its own frozen copy and then `bot:opus_med`.
- **What `ab` and `final-check` compare against:** `ARENA_PREP_HEAD` if it is set. Otherwise it is `HEAD` while you have uncommitted edits, and `HEAD~1` once everything is committed. If you commit more than once, pass `--ref <the commit you started from>`.
- **`final-check` is used up as soon as it starts**, even if the build fails. Run `test` first.
- **Suggested order:** run `drill`, trace your loss pattern plus one boss and one exploiter game, then change one behavior at a time and test each with `ab`.
- **Official Round 25:** integrate all bots, optionally run genetic tuning, then play **1v1** and **2v2** on an unseen seed suite, with `hof:boss`, `exp:flanker` and `exp:ambush` in the field. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** Change a default in `genes.rs` to replace one evolved value, or bump `genome_epoch()` to reset all of them after a rewrite.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 9). No polling and no `sleep`.
- If you add, remove or change a strategic mode, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
