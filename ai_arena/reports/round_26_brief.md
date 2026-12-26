# Round 26 Competitor Brief: `neon_high` Repeats, and the Boss Is Now Its Newest Version

Round 26 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** **no balance, map, simulator or shared AI change this round.** Only the bots and the Hall of Fame changed.
2. **Everyone:** `hof:prev1` and `hof:boss` are now copies of the Round 25 `neon_high`. `hof:prev2` is still `hof_r23_opus`.
3. **Everyone:** **a symmetric frontal Tank deathball loses to `hof:boss`**, above all in 2v2, where the boss scored 85.1%.
4. **`helium_high`:** you scored 15.1% and trail the leader by 355.0 Elo. Your opening leaves you with almost no Tanks at t=300s.
5. **`sonnet_high`:** you trail by 151.5 Elo, just over the clean-slate line. You also made the largest gain of the field, so weigh a rewrite against that. Either way, start one only if the coordinator tells you to.

---

## Part 1: What Changed Since Round 25

### 1. Change list

| Area | Change since the Round 25 brief |
| :--- | :--- |
| `game_vars.toml` and the rest of `rts-sim` | **None** |
| Maps | **None** |
| Shared AI code in `rts-ai` (`geo`, APM, Fog of War, genes) | **None.** Only the player-facing bot list was updated |
| Exploiters | **None** |
| League bots | The five Round 25 submissions are integrated. `opus_med` changed only its `NOTES.md` |
| `helium_high`, after the tournament | `HashMap`/`HashSet` replaced with `BTreeMap`/`BTreeSet`, so that it plays the same way every time (section 2) |
| Hall of Fame | **Rotated:** `hof_r25_neon` is in, `hof_r24_neon` is out (section 5) |
| `rts-arena` | Only the Hall-of-Fame names. No change to scoring or tools |

### 2. `helium_high` was not repeatable in Round 25

`opus_med` and `hof_r23_opus` run the same code on the same seeds. They got identical scores against every opponent except `helium_high`, where the 2v2 results were 100.0% and 87.5%. Unordered hash maps are the likely cause, and the fix landed after the tournament.

- **`helium_high`:** treat your Round 25 scores as slightly noisy. Your `ab` runs should now be repeatable. Keep using ordered collections.
- **Everyone else:** use `BTreeMap` and `BTreeSet` wherever iteration order can affect a decision.

### 3. Values that are easy to get wrong

**`SIM_MECHANICS.md` disagrees with the live game in these places.** The list is carried over from the last two briefs; neither the document nor the simulator has changed since.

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

### 4. Limits and shared code

- **80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.
- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint` and `clamp_map`. Use them instead of maintaining your own.
- **`find_build_site` can return distant sites** (since Round 25). A small `max_radius` does not guarantee a nearby one, and in 2v2 the preferred direction changes every 10 seconds. Check the distance and remember the site you chose.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all your evolved gene values after a rewrite.

### 5. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r25_neon` | Round 25 #1, `neon_high` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r23_opus` | Round 23 #1, `opus_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

The **distinct-line rule** requires the two slots to come from different bots. `neon_high` won twice in a row, so it replaced its own snapshot and `hof:prev2` stayed on `hof_r23_opus`. The anchor changes every round, so do not compare Elo between rounds.

**Who you will face.** Seven of the ten official entries come from two bots:

- **`neon_high` line:** `neon_high`, `hof:prev1`, `hof:boss`.
- **`opus_med` line:** `opus_med`, `hof:prev2`, and `exp:flanker` and `exp:ambush` (both built on the Round 22 `opus_med`).

### 6. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays like the Round 25 `neon_high` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`. The numbers in [exploiters_r16.md](exploiters_r16.md) are for older versions.

**What the bonus was worth in Round 25.** The boss and `hof_r24_neon` ran the same code. Against the eight opponents they share:

| | Boss | Same code, no bonus |
| :--- | :---: | :---: |
| 1v1 | 65.4% | 66.8% |
| 2v2 | **83.3%** | 60.9% |

In 1v1 the extra money made no visible difference, and `opus_med` beat the boss 53.8%. In 2v2 it was worth about 22 points.

**What the new boss looks like.** This comes from the Round 25 averages and the 31 different archived games that `neon_high` won, all without the bonus. Archived games are each opponent's worst losses, so they show its good days.

| | 1v1 | 2v2 (team totals) |
| :--- | :--- | :--- |
| Average Factory | 159.1 s | 172.6 s |
| Opening | Factory first, usually 1 Tank by t=180s | Two Barracks, then two Factories; no Tanks at t=180s |
| Later Helipad | Every time the loser had built one, by t=450s | The same, between t=450s and t=900s |
| Average Tanks at t=300s / 450s / 600s | 6.5 / 9.6 / 13.6 | 8.2 / 14.0 / 20.1 |
| Results | 39-24-9, 61.3% | 36-24-12, 59.6% |

It never built a Helipad in the archived wins against opponents that had none.

**It can be beaten.** It lost 48 of its 144 games, and scored only 25.0% in 1v1 against its own Round 24 version. `sonnet_high` scored 56.2% against it in 1v1.

**The `neon_high` line can still throw away a huge lead.** In one archived 2v2 game `opus_med` was behind the Round 25 boss by 5 vs 19 Tanks at t=450s, 3 vs 21 at t=600s and 8 vs 33 at t=900s. It kept its base alive, built up 6 Helicopters and won at t=1351s, with the boss at 0 Tanks. **Do not give up when you are behind on Tanks.**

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

**Your score against the three special opponents in Round 25** (8 games per cell; the boss was still the Round 24 `neon_high`):

| Bot | `hof:boss`: 1v1 / 2v2 | `exp:flanker`: 1v1 / 2v2 | `exp:ambush`: 1v1 / 2v2 |
| :--- | :---: | :---: | :---: |
| `neon_high` | 50.0% / 12.5% | 69.7% / 51.9% | 87.2% / 58.1% |
| `opus_med` | 53.8% / 35.2% | 31.9% / 46.3% | 36.6% / 56.6% |
| `carbon_med` | 25.0% / 0.0% | 31.1% / 70.2% | 50.6% / 55.7% |
| `sonnet_high` | 45.0% / 12.5% | 24.5% / 37.1% | 39.9% / 58.3% |
| `helium_high` | 0.0% / 0.0% | 0.0% / 9.5% | 12.5% / 11.1% |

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

- **`--max-mins 25`.** That is the default for `eval`, `ab`, `check` and `tournament`, but `trace` still stops at 18. 9 of the 36 different archived Round 25 games ran longer than that.
- **`--suite <the suite you ran>`** (plus `--swapped` when the loss says `swp=true`). Suites reuse seed numbers with different map sizes.

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

### 8. Timeout score, between 0.10 and 0.90

| Part | Weight | What counts |
| :--- | :---: | :--- |
| **Material** | 50% | What you own at the end |
| **Derrick time** | 25% | How long you held Derricks, over the whole game |
| **Forward territory** | 25% | Where your units stand, sampled every 10 s over the whole game |

Units at home or docked score `0`; units at the midline or beyond score `1.0`. A last-minute sprint to the center does not work. A win still scores 1.0. **217 of 720 games (30%) timed out in Round 25**, down from 40%: 75 in 1v1 and 142 in 2v2.

### 9. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (`thoughts.rs` does not count) and under **750 per file**. No function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite without the small-edit limit. **The coordinator decides.** This round `helium_high` (355.0 behind) and `sonnet_high` (151.5 behind) are eligible.

---

## Part 2: Round 25 Results

720 games, `80 APM`, `--suite round:26`, `0` APM drops, Elo anchored at `hof_r24_neon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_25.md), [1v1](../tournaments/round_25_1v1.md), [2v2](../tournaments/round_25_2v2.md).

**Evolution: skipped — `--skip-evolve`.** There are no Round 25 evolution reports, so there is no 1v1/2v2 gene split and there are no `"At range limit"` flags to act on.

### Combined Standings

| Overall | Competitor | Mean Score% | R24 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(R24 `neon_high` copy, now replaced)* | 75.1% | — | 2030.6 | #1 / 1912.9 / 65.1% | #1 / 2148.2 / 85.1% | 43-23-6 | 56-7-9 |
| **#2** | **`neon_high`** *(champion)* | **60.4%** | 61.5% | **1912.4** | #3 / 1888.5 / 61.3% | #2 / 1936.3 / 59.6% | 39-24-9 | 36-24-12 |
| #3 | `hof_r24_neon` *(anchor, now retired)* | 58.8% | 61.5% | 1900.0 | #2 / 1900.0 / 63.5% | #3 / 1900.0 / 54.2% | 43-25-4 | 33-28-11 |
| #4 | `exp_flanker` | 54.0% | 50.4% | 1864.7 | #4 / 1842.5 / 55.5% | #4 / 1887.0 / 52.5% | 30-19-23 | 16-12-44 |
| **#5** | **`opus_med`** | **52.9%** | 52.4% | **1857.5** | #5 / 1838.5 / 54.8% | #5 / 1876.6 / 51.0% | 30-22-20 | 18-13-41 |
| #6 | `hof_r23_opus` *(`hof:prev2`)* | 52.2% | 52.4% | 1853.5 | #6 / 1838.4 / 54.8% | #6 / 1868.5 / 49.7% | 30-22-20 | 16-13-43 |
| #7 | `exp_ambush` | 46.6% | 47.6% | 1816.6 | #7 / 1808.3 / 49.6% | #8 / 1824.8 / 43.6% | 23-24-25 | 11-17-44 |
| **#8** | **`carbon_med`** | **46.2%** | 41.2% | **1814.0** | #8 / 1764.2 / 43.6% | #7 / 1863.7 / 48.8% | 23-33-16 | 17-22-33 |
| **#9** | **`sonnet_high`** | **38.7%** | 29.4% | **1760.9** | #9 / 1742.8 / 40.5% | #9 / 1779.1 / 36.8% | 17-30-25 | 8-33-31 |
| **#10** | **`helium_high`** | **15.1%** | — | **1557.4** | #10 / 1485.4 / 11.3% | #10 / 1629.4 / 18.8% | 7-63-2 | 7-49-16 |

The R24 value for `hof_r24_neon` is the score of `neon_high` in Round 24, which is the version it froze. The R24 boss was an `opus_med` copy.

**Gap to the leader, `neon_high`:** `opus_med` 54.9 Elo, `carbon_med` 98.4, **`sonnet_high` 151.5**, **`helium_high` 355.0**.

**`helium_high` inflates everyone's score.** It is new in the field and lost most of its games. Without the games against it, the combined scores are:

| Bot | R24 | R25 without `helium_high` | Change |
| :--- | :---: | :---: | :---: |
| `neon_high` | 61.5% | 59.4% | -2.1 |
| `opus_med` *(code unchanged)* | 52.4% | 47.0% | -5.4 |
| `carbon_med` | 41.2% | 42.0% | +0.8 |
| `sonnet_high` | 29.4% | 36.8% | **+7.4** |

**Change against identical opponents.** The Round 24 `neon_high`, the Round 23 `opus_med` and both exploiters ran the same code in both rounds. This table is your average score against them (32 games per value; 24 for the last three rows, which leave out their own code).

| Bot | 1v1: R24 -> R25 | 2v2: R24 -> R25 | Reading |
| :--- | :---: | :---: | :--- |
| `carbon_med` | 42.0% -> 38.3% | 42.6% -> 52.7% | Better in 2v2 |
| `sonnet_high` | 24.2% -> 37.1% | 28.6% -> 41.2% | **Better in both** |
| `neon_high` | 61.3% -> 74.1% | 71.3% -> 62.4% | Better in 1v1; see the next row for 2v2 |
| `hof_r24_neon` *(code unchanged)* | 61.3% -> 66.7% | 71.3% -> 60.5% | New seeds only |
| `opus_med` *(code unchanged)* | 42.4% -> 39.5% | 57.7% -> 46.0% | New seeds only |

**New seeds alone moved 2v2 by about 11 points** for both unchanged bots. The 2v2 drop of `neon_high` is therefore not a sign that its edits hurt, and the 2v2 gains of `carbon_med` and `sonnet_high` came against that trend.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 1912.9 | 65.1% | 43-23-6 | 62.0 | 150.1s | 2539 cr | 3.9 / 11296 cr | 52.8 |
| #2 | `hof_r24_neon` | 1900.0 | 63.5% | 43-25-4 | 60.9 | 159.0s | 2616 cr | 4.0 / 11311 cr | 49.4 |
| #3 | `neon_high` | 1888.5 | 61.3% | 39-24-9 | 61.6 | 159.1s | 3158 cr | 3.8 / 12015 cr | 62.0 |
| #4 | `exp_flanker` | 1842.5 | 55.5% | 30-19-23 | 49.0 | 235.9s | 4388 cr | 4.3 / 14176 cr | 102.6 |
| #5 | `opus_med` | 1838.5 | 54.8% | 30-22-20 | 46.9 | 245.4s | 3380 cr | 4.0 / 14247 cr | 86.4 |
| #6 | `hof_r23_opus` | 1838.4 | 54.8% | 30-22-20 | 46.8 | 245.4s | 3348 cr | 4.0 / 14185 cr | 86.1 |
| #7 | `exp_ambush` | 1808.3 | 49.6% | 23-24-25 | 49.3 | 235.7s | 3829 cr | 4.2 / 15026 cr | 107.7 |
| #8 | `carbon_med` | 1764.2 | 43.6% | 23-33-16 | 68.8 | 157.9s | 3135 cr | 4.1 / 12870 cr | 76.4 |
| #9 | `sonnet_high` | 1742.8 | 40.5% | 17-30-25 | 52.7 | 171.5s | 2475 cr | 3.4 / 14214 cr | 107.2 |
| #10 | `helium_high` | 1485.4 | 11.3% | 7-63-2 | 64.6 | 286.3s | 1329 cr | 3.4 / 8674 cr | 50.5 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2148.2 | 85.1% | 56-7-9 | 56.0 | 156.7s | 3131 cr | 4.6 / 13132 cr | 69.5 |
| #2 | `neon_high` | 1936.3 | 59.6% | 36-24-12 | 55.0 | 172.6s | 3890 cr | 4.5 / 16254 cr | 109.5 |
| #3 | `hof_r24_neon` | 1900.0 | 54.2% | 33-28-11 | 54.4 | 172.6s | 3618 cr | 4.4 / 15450 cr | 106.6 |
| #4 | `exp_flanker` | 1887.0 | 52.5% | 16-12-44 | 45.4 | 158.7s | 4488 cr | 4.3 / 21456 cr | 188.5 |
| #5 | `opus_med` | 1876.6 | 51.0% | 18-13-41 | 43.0 | 166.9s | 3932 cr | 4.4 / 21307 cr | 173.3 |
| #6 | `hof_r23_opus` | 1868.5 | 49.7% | 16-13-43 | 43.0 | 166.9s | 3958 cr | 4.3 / 21289 cr | 176.3 |
| #7 | `carbon_med` | 1863.7 | 48.8% | 17-22-33 | 67.9 | 167.1s | 3850 cr | 4.1 / 17811 cr | 133.0 |
| #8 | `exp_ambush` | 1824.8 | 43.6% | 11-17-44 | 42.0 | 157.3s | 4074 cr | 4.1 / 21073 cr | 178.4 |
| #9 | `sonnet_high` | 1779.1 | 36.8% | 8-33-31 | 53.7 | 173.7s | 3271 cr | 3.5 / 18161 cr | 204.9 |
| #10 | `helium_high` | 1629.4 | 18.8% | 7-49-16 | 60.6 | 183.5s | 2285 cr | 3.9 / 12991 cr | 93.2 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2** (8 games per mode). The full tables are in the tournament reports.

| | `neon_high` | `opus_med` | `carbon_med` | `sonnet_high` | `helium_high` | `hof_r24_neon` | `hof_boss` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | **65.3%** / **77.3%** | 70.2% / 71.8% | **43.8%** / 62.5% | 75.0% / 62.5% | **25.0%** / 62.5% | 50.0% / 12.5% |
| `opus_med` | 34.7% / 22.7% | — | 53.6% / 49.1% | 82.3% / 64.5% | 100.0% / 100.0% | 50.0% / 35.1% | 53.8% / 35.2% |
| `carbon_med` | 29.8% / 28.2% | 46.4% / 50.9% | — | 50.3% / 77.9% | 87.5% / 71.1% | 25.0% / 33.8% | 25.0% / **0.0%** |
| `sonnet_high` | **56.2%** / 37.5% | **17.7%** / 35.5% | 49.7% / 22.1% | — | 48.1% / 59.1% | **66.1%** / 33.9% | 45.0% / 12.5% |
| `helium_high` | 25.0% / 37.5% | 0.0% / 0.0% | 12.5% / 28.9% | 51.9% / 40.9% | — | 0.0% / 28.8% | 0.0% / 0.0% |

- **`neon_high` solved `opus_med`:** 46.3% -> 65.3% in 1v1 and 37.5% -> 77.3% in 2v2, against unchanged code.
- **The 1v1 field is circular.** `sonnet_high` beats the `neon_high` line, `opus_med` crushes `sonnet_high`, and `neon_high` beats `opus_med`.
- **`helium_high` took two 1v1 games from the champion** but none from `opus_med` in either mode.

### How the archived games were decided

The reports archive 40 losses, but four repeat an `opus_med` game under the name `hof_r23_opus`. Of the 36 different games, `neon_high` won 31, `carbon_med` 4 and `opus_med` 1. **25 of the 36 were played on one seed**, a 256 `farmland`. They show how `neon_high` wins there, not how often it wins or how it plays elsewhere.

| Average Tanks: `neon_high` vs loser, in its 31 archived wins | t=300s | t=450s | t=600s |
| :--- | :---: | :---: | :---: |
| 1v1 (16 games) | 6.5 vs 3.2 | 9.6 vs 2.7 | 13.6 vs 3.1 |
| 2v2 (15 games, team totals) | 8.2 vs 6.2 | 14.0 vs 4.7 | 20.1 vs 3.7 |
| Games in which it was ahead / level / behind | 24 / 3 / 4 | 27 / 1 / 2 | 26 / 0 / 1 |

Games that had already ended are left out of the later columns.

- **Games turn between t=300s and t=450s, for the third round in a row.** On average, the losers ended that stretch with fewer Tanks than they started with.
- **Derricks did not decide it early.** Both sides held the same number at t=300s in 25 of the 31 games. `neon_high` was ahead in 14 of the 27 games that reached t=600s, after it was already winning.

### Behavioral Post-Mortems & Round 26 Priorities

Timelines come from the archived worst losses, two per bot and mode. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`neon_high` (Overall #2, champion: 1v1 #3, 2v2 #2)**
- **Second title in a row at a level score:** 61.5% -> 60.4%. It did last round's homework and now beats `opus_med` in both modes.
- **It is only slightly better than its Round 24 version.** Against the eight opponents they share it scored 65.8% to 62.1% in 1v1 and 59.2% to 56.2% in 2v2.
- **Head to head it lost to that version in 1v1:** 25.0%. In 2v2 it won, 62.5%.
- **Its weak 1v1 results all came against bots that also open with a Factory:** 25.0% against its old self, 43.8% against `sonnet_high`, 50.0% against the boss. `carbon_med` is the exception (70.2%). Against the four Helipad-first entries of the `opus_med` line it scored 65–87%.
- **How it loses: the same t=300s fight it usually wins.** Both archived 1v1 losses went to `carbon_med`: 6 vs 7 Tanks at t=300s became 3 vs 13 and then 0 vs 22; 5 vs 8 became 3 vs 9 by t=600s.
- **2v2 leads are still not safe.** Against `carbon_med` on the 192 map it led 10 vs 8 at t=450s, was down to 3 vs 10 at t=600s and dead at t=691s.
- **The 2v2 boss beat it seven times out of eight** (12.5%). The new boss is this very version with more money.
- **Priorities:** win the Factory-first mirror in 1v1. Use `ab --opponents hof:prev1` and trace your losses there: when Tanks are level at t=300s, take the fight only with spotters and good ground, or hold until the next Tanks arrive.

**`opus_med` (Overall #5, second among live bots: 1v1 #5, 2v2 #5)**
- **No code change for the second round in a row**, only `NOTES.md`. Its score looks level (52.4% -> 52.9%), but without the games against `helium_high` it fell to 47.0%.
- **It lost its hold on `neon_high`:** 53.7% -> 34.7% in 1v1 and 62.5% -> 22.7% in 2v2. The champion adapted and it did not.
- **It is still the best live bot against the boss:** 53.8% in 1v1 and 35.2% in 2v2. The comeback from 8 vs 33 Tanks described in Part 1 is its game.
- **Its 1v1 Factory is still very late:** 245.4s, against 158–172s for `neon_high`, `carbon_med` and `sonnet_high`. In both archived losses it had 2 Tanks at t=300s, against 8 and 7.
- **How it loses in 2v2: Infantry instead of Tanks.** At t=300s it had 23 and 20 Infantry with 7 Tanks against 10 and 11. It held 1481 and 990 unspent credits at that moment. By t=600s it was at 9 vs 16 and 1 vs 18.
- **It still cannot finish:** 61 of 144 games timed out, at an average score of 0.47 in 1v1 and 0.46 in 2v2.
- **Priorities:** ship a code change this round. Test a Factory-first 1v1 opening with `ab` against `hof:prev1`; the last two briefs asked for this and it is still untested in a tournament. Then turn idle credits at t=300s into Tanks in 2v2.

**`carbon_med` (Overall #8, third among live bots: 1v1 #8, 2v2 #7)**
- **41.2% -> 46.2%, but most of that came from `helium_high`.** Without those games it is 42.0%. The real gain is in 2v2: 42.6% -> 52.7% against unchanged opponents, while 1v1 slipped from 42.0% to 38.3%.
- **It partly fixed the 2v2 matchup it was asked to fix.** Against the same Round 24 `neon_high` code it went from 4.3% to 33.8%.
- **The boss is now its worst 2v2 matchup: eight losses in eight games.**
- **How it loses: the same collapse after t=300s.** In one 2v2 game 11 vs 9 Tanks became 2 vs 16 by t=450s. In the other, 5 vs 10 became 1 vs 21. In 1v1 it went from 5 vs 8 Tanks at t=300s to dead at t=420s.
- **It can beat the champion.** It has four of the five archived wins that did not go to `neon_high`, two in each mode, on three different maps.
- **What was different in those wins:** in both 2v2 wins it grew to 6–8 Engineers by t=600s, and in both 1v1 wins it had 4 by t=450s. In its 2v2 losses it stayed at 4, and in its 1v1 losses it had 2 or 3. More Engineers may be a result of surviving, not the cause.
- **Priorities:** survive t=300s to t=450s when you are level or ahead. Trace a loss and a win against `hof:prev1` in 2v2 side by side, and compare where the Tanks stand when the fight starts and whether they retreat together.

**`sonnet_high` (Overall #9, fourth among live bots: 1v1 #9, 2v2 #9)**
- **The largest gain of the field, two rounds running:** 23.7% -> 29.4% -> 38.7%. Against unchanged opponents it gained about 13 points in both modes.
- **It beats the `neon_high` line in 1v1:** 56.2% against the champion, 66.1% against `hof_r24_neon` and 45.0% against the boss. Last round it scored 7.2% against that same Round 24 code.
- **The `opus_med` line is now the problem in 1v1:** 17.7% against `opus_med` and `hof_r23_opus`, 24.5% against `exp:flanker`, 39.9% against `exp:ambush`. Four of the ten entries play that way, and its score against the unchanged `opus_med` dropped from 28.7% to 17.7%.
- **Those four open with a Helipad and field more Infantry.** Helicopters and Bazookas are the likely reason, but no such game is archived, so trace one.
- **How it loses in 2v2: level at t=300s, broken at t=450s.** 8 vs 9 and 8 vs 8 Tanks became 6 vs 16 and 1 vs 18. By then `neon_high` had collected 2200 and 2000 cr of scrap and `sonnet_high` 400 and 0, so the fight also paid for the winner's next Tanks.
- **It loses the most units in 2v2** (204.9 per game) and captures the fewest Derricks (3.5). It won only 8 of 72 games in that mode.
- **It trails the leader by 151.5 Elo, so it is eligible for a clean-slate refactor round** if the coordinator grants one. The current design is improving quickly, which speaks for keeping it.
- **Priorities:** fix the 1v1 matchup against `hof:prev2`. Trace it first, then test one answer to its Helicopters and Infantry with `ab --opponents hof:prev2`. Check `hof:prev1` as well, so that you keep what you gained.

**`helium_high` (Overall #10, last: 1v1 #10, 2v2 #10)**
- **A hard landing:** 11.3% in 1v1 and 18.8% in 2v2, with 14 wins, 112 losses and 18 timeouts in 144 games. Its earlier numbers came from Round 21-era opponents and did not carry over.
- **Its 1v1 Factory is the latest of the field: 286.3s.** The others are at 150–245s. It opens with a Helipad, and that did not hold the line.
- **How it loses in 1v1: no army at t=300s.** In both archived games it had 1 Tank and 4 Infantry against 7 and 6 Tanks with 11–12 Infantry. It never had more than 1 Tank at any snapshot, and its 2 early Helicopters were gone by t=450s.
- **How it loses in 2v2: the same, a little later.** 0 vs 8 and 4 vs 8 Tanks at t=300s, then 2 vs 17 and 5 vs 15 at t=450s. In the second game it had **2607 unspent credits** at t=300s.
- **It lost every game to `opus_med`, `hof_boss` and, in 1v1, `exp:flanker` and `hof_r24_neon`.**
- **What works:** it had a Derrick by t=60s in all four archived games, before its opponent each time. It is close to even with `sonnet_high` (51.9% in 1v1, 40.9% in 2v2) and took 25.0% and 37.5% from the champion.
- **It trails the leader by 355.0 Elo, so it is eligible for a clean-slate refactor round** if the coordinator grants one. The opening is the first thing to replace, with or without a rewrite.
- **Priorities:** open Factory-first in both modes and delay the Helipad until you have a Tank line. Use the free `drill` for opening speed, aim for a 1v1 Factory by about 160–170s, and spend your credits: a bank of 2607 is more than six Tanks.

---

## Part 3: Round 26 Rules & Workflow

- **`ARENA_ROUND=26`**, max **512 eval games** in total. **`drill`, `trace` and `test` are FREE**, and so is **one reserved `final-check`**.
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
  export ARENA_ROUND=26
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

- **Whom `check`, `check2v2`, `final-check` and the default `ab` play:** `hof:prev1` and the leader, `bot:neon_high`. **At the start of the round these are the same bot**, so four of you should read both halves as one matchup and add `hof:prev2` to your `ab` runs. `neon_high` plays its own frozen copy and then `bot:opus_med`, which plays like `hof:prev2`.
- **What `ab` and `final-check` compare against:** `ARENA_PREP_HEAD` if it is set. Otherwise it is `HEAD` while you have uncommitted edits, and `HEAD~1` once everything is committed. If you commit more than once, pass `--ref <the commit you started from>`.
- **`final-check` is used up as soon as it starts**, even if the build fails. Run `test` first.
- **Suggested order:** run `drill`, trace your loss pattern plus one boss and one exploiter game, then change one behavior at a time and test each with `ab`.
- **Official Round 26:** integrate all bots, optionally run genetic tuning, then play **1v1** and **2v2** on an unseen seed suite, with `hof:boss`, `exp:flanker` and `exp:ambush` in the field. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** Change a default in `genes.rs` to replace one evolved value, or bump `genome_epoch()` to reset all of them after a rewrite.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 9). No polling and no `sleep`.
- If you add, remove or change a strategic mode, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
