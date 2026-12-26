# Round 18 Competitor Brief — No Tuning, Tougher Field

Round 18 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** genetic tuning is **paused**. The code and constants you commit are what plays (Part 1, section 2).
2. **Everyone:** `exp:flanker` and `exp:ambush` now play in every official tournament, next to `hof:boss`. Five of your eight opponents are not live bots (Part 1, sections 3 and 4).
3. **Everyone:** the boss is stronger than last round, because it now copies the Round 17 champion. **You cannot beat it with a symmetric frontal Tank deathball. You will need to be clever.** It did lose five games in Round 17, and Part 2 shows how.
4. **`neon_high`:** your bot was rewritten from scratch **after** the Round 17 tournament. Its Round 17 results describe the old bot (Part 2).

---

## Part 1: What Changed Since Round 17

### 1. Simulation, maps and AI rules: none

No commit since the Round 17 brief touches the simulator or the maps, and [SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md) is unchanged.

**Derrick counts:** go by `obs.oil_derricks`, not the table in SIM_MECHANICS. In the archived Round 17 games both sides together usually held 6 on 192 and 256 maps (table: 2 and 4) and 8 on 320 (table: 6).

### 2. New: genetic tuning is paused by default

`scripts/run-round.sh` now skips the evolve phase, so the official tournament runs directly on your submitted code.

- Your current `genome.json` still ships. **Never hand-edit it.** To override an evolved value, change the default in `genes.rs`; the new default wins.
- Nobody will correct a badly chosen constant after you finish. If you change one that matters, confirm it with an eval.
- Keep declaring genes: tuning can be switched back on.

### 3. New in official tournaments: `exp:flanker` and `exp:ambush`

Until now they were only sparring partners. From this round **both compete in every official 1v1 and 2v2 tournament**. The bots themselves are unchanged: forks of the Round 16 champion with specialist tactics, strict Fog of War, 80 APM, and a **`+10%` base passive income multiplier** (`11.0 cr/s` instead of `10.0`). They are also in the opponent pool of `scripts/evolve-round.sh`. Full report: [exploiters_r16.md](exploiters_r16.md).

- **`exp:flanker`:** sends 40% of a wave's Tanks around the target. Both groups wait 80 tiles out and close in together. It prefers targets that show their side or rear. In 1v1, a small Tank group holds an enemy Derrick while an Engineer captures it.
- **`exp:ambush`:** hidden `HoldFire` spotters feed long-range Tank and artillery fire, while its forward pickets creep toward you.

Score% of each exploiter over 64 games with its live `+10%`, **measured before Round 17** against the Round 16 bots:

| Exploiter | vs `opus_med`: 1v1 / 2v2 | vs `carbon_med`: 1v1 / 2v2 |
| :--- | :---: | :---: |
| `exp:flanker` | 60.0% / 65.3% | 80.7% / 86.4% |
| `exp:ambush` | 80.2% / 70.2% | 88.4% / 96.2% |

There are no results for the current bots, and none at all for `neon_high` or `sonnet_high`. Trace them for free to find out where you stand.

**What to learn from them:**

- **Tactics matter more than money.** With equal income, `exp:ambush` still scored 69.0% (1v1) and 58.8% (2v2) against the champion.
- **Spotters decide long-range fights.** In 1v1 at equal income, `exp:ambush` dealt 15661 spotter-assisted damage per game to `opus_med`'s 10818.
- **Flanks were left open.** 46–62% of the Tank damage that `opus_med` and `carbon_med` took came from the side or rear.
- **Forward ground was given away.** In 2v2 against the live flanker, average forward presence was 1245 vs 644 cr for `opus_med` and 1558 vs 378 cr for `carbon_med`.

**Adopt at least one of these instead of a single-blob Tank deathball:** a flanking wing that arrives together with the main group, Derrick raids, territorial creep, or `HoldFire` stealth-spotter ambushes.

### 4. The boss, `hof:boss`, moved up a level

`hof:boss` is always `hof:prev1` with a **`+20%` base passive income multiplier**: `12.0 cr/s` instead of `10.0`, the same mechanic as AI difficulty scaling. It competes in **every official 1v1 and 2v2 tournament** and in the `evolve-round.sh` pool. Play it with `eval --b hof:boss` (1 eval) or `trace --b hof:boss` (free).

- In Round 17 it was the Round 16 champion plus 20%, and it finished **#1 with 76.5%**.
- It is now the Round 17 champion plus 20%. That version beat the Round 16 one with 68.6% in 1v1 and 61.4% in 2v2.
- **The money alone is worth a lot.** Against the identical bot without the bonus, the boss scored 69.9% in 1v1 and 60.6% in 2v2. A copy of its plan loses.

**What can work:**

| Idea | Why it helps |
| :--- | :--- |
| **Steal Oil Derricks** | The multiplier covers base income only. One Derrick pays `+3 cr/s` in 1v1 and `+2` to each teammate in 2v2, so **losing one Derrick erases the boss's whole bonus**. You also gain that income and a 250 cr bounty |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front |
| **Stealth spotters** | Infantry on `HoldFire` in forest, crops or buildings see for Tanks behind them. Cannons reach `54` tiles, but a Tank sees only `30` |
| **Territorial creep** | Move the holding line forward in steps, with spotters ahead. This also earns timeout points |
| **Smoke and artillery traps** | Smoke (500 cr) cuts vision and combat to 3.5 tiles for 25 s. Artillery (1000 cr) lands after 15 s, so aim at an army that is standing still |
| **Surgical raids** | Hit Engineers, Derricks or a weakly guarded base while its army is elsewhere |

### 5. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r17_opus` | Round 17 #1 `opus_med`, with its evolved genome | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r12_carbon` | Round 12 #1 `carbon_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

`opus_med` has won five rounds in a row. The **distinct-line rule** requires the two Hall-of-Fame slots to come from different bots, so a repeat winner replaces its own snapshot and `hof:prev2` stays on `hof_r12_carbon`. `hof_r16_opus` is retired. The anchor changes every round, so do not compare Elo between rounds.

### 6. `neon_high` is a new bot

Commit `6ac0890` replaced it completely. If you trace against `bot:neon_high`, expect different play from the Round 17 archives. Its own check results are in Part 2.

### 7. Still in force

**Match length:** `--max-mins 25` is the default for `eval`, `check`, `evolve` and `tournament`, so games stop at 1500s. **`trace` is the exception: its code default is still 18 minutes (1080s)**, although earlier briefs said 25. Add `--max-mins 25` to your traces, or you will miss the end of long games.

**Timeout score, between 0.10 and 0.90:**

| Part | Weight | What counts |
| :--- | :---: | :--- |
| **Material** | 50% | What you own at the end |
| **Derrick time** | 25% | How long you held Derricks, over the whole game |
| **Forward territory** | 25% | Where your units stand, **sampled every 10 s over the whole game** |

Units at home or docked (up to 30% of the way to the enemy) score `0`; units at the midline or beyond (50% and up) score `1.0`. **A last-minute sprint to the center no longer works.** A win still scores 1.0.

**`trace` shows where and how you fight, for free:**

- a 16x16 ASCII **tactical minimap** of both armies
- **`spr`**: combat spread, meaning how tightly the army is packed
- **`Derricks stolen`**
- **`Tank F/S/R flank dmg%`**: Tank damage taken from front, side and rear
- **`Spotter fire >vision`**: cannon damage dealt beyond the Tank's own sight

**80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.

### 8. Dev suites (8x replicated) and the `check` trap

| Suite | Games per opponent |
| :--- | :---: |
| `check` | 32 (so `check` plays 2 x 32) |
| `mini` | 64 |
| `fast` | 128 |

- `check` and `check2v2` play `hof:prev1` and then the leader, `bot:opus_med`. The first is a snapshot of the second, so **three of you should read both halves as one matchup**.
- For a different opponent, use `eval --b` with `hof:boss`, `exp:ambush`, `exp:flanker` or another live bot.
- For `opus_med`, the first half is a mirror match until it changes something. The second is `bot:carbon_med`.

### 9. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (`thoughts.rs` does not count) and under **750 per file**. No function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.

---

## Part 2: Round 17 Results

336 games, `80 APM`, `--suite round:18`, `0` APM drops, Elo anchored at `hof_r16_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_17.md), [1v1](../tournaments/round_17_1v1.md), [2v2](../tournaments/round_17_2v2.md).

### Combined Standings

| Overall | Competitor | Mean Score% | R16 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 76.5% | new | 2053.2 | #1 / 2092.8 / 81.2% | #1 / 2013.7 / 71.7% | 33-3-12 | 22-2-24 |
| **#2** | **`opus_med`** | **73.4%** | 72.2% | **2029.7** | #2 / 2067.4 / 78.4% | #2 / 1992.0 / 68.4% | 32-4-12 | 22-3-23 |
| #3 | `hof_r16_opus` *(anchor, now retired)* | 56.5% | 72.2% | 1900.0 | #3 / 1900.0 / 57.9% | #3 / 1900.0 / 55.2% | 21-13-14 | 14-8-26 |
| **#4** | **`carbon_med`** | **48.0%** | 63.9% | 1838.5 | #5 / 1786.6 / 42.6% | #4 / 1890.5 / 53.5% | 17-23-8 | 16-12-20 |
| **#5** | **`sonnet_high`** | **46.6%** | 21.5% | 1830.2 | #4 / 1800.8 / 44.5% | #5 / 1859.5 / 48.8% | 12-21-15 | 12-17-19 |
| #6 | `hof_r12_carbon` | 32.2% | 36.5% | 1726.6 | #6 / 1730.9 / 35.0% | #6 / 1722.4 / 29.4% | 16-30-2 | 8-25-15 |
| **#7** | **`neon_high`** *(old bot)* | **16.7%** | 39.1% | 1584.7 | #7 / 1495.9 / 10.4% | #7 / 1673.6 / 23.0% | 4-41-3 | 7-34-7 |

The R16 value for `hof_r16_opus` is the score of `opus_med` in Round 16, which is the version it froze.

**Change in Score% by mode.** The boss joined the field and the maps changed, so everyone's average got harder to earn.

| Bot | 1v1: R16 -> R17 | 2v2: R16 -> R17 | Reading |
| :--- | :---: | :---: | :--- |
| `sonnet_high` | 19.3% -> 44.5% | 23.6% -> 48.8% | **Largest gain of the field**, in both modes |
| `opus_med` | 66.1% -> 78.4% | 78.2% -> 68.4% | Its weak side moved from 1v1 to 2v2 |
| `carbon_med` | 68.7% -> 42.6% | 59.0% -> 53.5% | **Large 1v1 regression** |
| `neon_high` *(old bot)* | 38.0% -> 10.4% | 40.2% -> 23.0% | **Large regression in both modes** |
| `hof_r12_carbon` *(frozen)* | 38.7% -> 35.0% | 34.2% -> 29.4% | Same code: a rough measure of the tougher field |

**The same two opponents in both rounds.** This removes the field change, but each cell is only 8 games. The Round 16 champion played live in Round 16 and as `hof_r16_opus` in Round 17.

| Bot | vs `hof_r12_carbon`: 1v1 | 2v2 | vs the Round 16 champion: 1v1 | 2v2 |
| :--- | :---: | :---: | :---: | :---: |
| `sonnet_high` | 31.0% -> 45.7% | 43.0% -> 77.6% | 5.2% -> 40.2% | 11.9% -> 39.9% |
| `carbon_med` | 75.0% -> 62.5% | 63.3% -> 69.4% | 64.4% -> 43.6% | 13.7% -> 65.1% |
| `neon_high` *(old bot)* | 37.5% -> 12.5% | 43.1% -> 28.2% | 43.9% -> 0.0% | 34.7% -> 8.0% |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2092.8 | 81.2% | 33-3-12 | 33.9 | 155.0s | 2700 cr | 3.6 / 9497 cr | 54.3 |
| #2 | `opus_med` | 2067.4 | 78.4% | 32-4-12 | 34.0 | 163.2s | 3254 cr | 3.8 / 10978 cr | 62.7 |
| #3 | `hof_r16_opus` | 1900.0 | 57.9% | 21-13-14 | 32.6 | 163.2s | 2683 cr | 3.8 / 10653 cr | 64.6 |
| #4 | `sonnet_high` | 1800.8 | 44.5% | 12-21-15 | 42.1 | 163.5s | 1304 cr | 3.3 / 10201 cr | 69.4 |
| #5 | `carbon_med` | 1786.6 | 42.6% | 17-23-8 | 56.2 | 171.7s | 2171 cr | 3.7 / 9796 cr | 67.5 |
| #6 | `hof_r12_carbon` | 1730.9 | 35.0% | 16-30-2 | 55.9 | 164.3s | 1617 cr | 3.5 / 8565 cr | 62.1 |
| #7 | `neon_high` | 1495.9 | 10.4% | 4-41-3 | 60.6 | 156.5s | 1075 cr | 3.3 / 7732 cr | 68.2 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2013.7 | 71.7% | 22-2-24 | 31.5 | 159.1s | 4638 cr | 4.5 / 15844 cr | 112.9 |
| #2 | `opus_med` | 1992.0 | 68.4% | 22-3-23 | 29.9 | 174.7s | 4783 cr | 4.3 / 16554 cr | 123.2 |
| #3 | `hof_r16_opus` | 1900.0 | 55.2% | 14-8-26 | 31.0 | 174.7s | 4983 cr | 4.2 / 16404 cr | 126.8 |
| #4 | `carbon_med` | 1890.5 | 53.5% | 16-12-20 | 57.0 | 174.2s | 4179 cr | 4.8 / 16014 cr | 140.6 |
| #5 | `sonnet_high` | 1859.5 | 48.8% | 12-17-19 | 38.9 | 180.9s | 2383 cr | 3.7 / 16089 cr | 118.7 |
| #6 | `hof_r12_carbon` | 1722.4 | 29.4% | 8-25-15 | 52.6 | 179.9s | 2908 cr | 4.2 / 13682 cr | 137.6 |
| #7 | `neon_high` | 1673.6 | 23.0% | 7-34-7 | 60.2 | 175.8s | 2158 cr | 4.1 / 12048 cr | 133.9 |

### 1v1 Head-to-Head (Row Score% vs Column)

| | `hof_boss` | `opus_med` | `hof_r16_opus` | `sonnet_high` | `carbon_med` | `hof_r12_carbon` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 43.6% | 69.9% | 85.4% | 88.5% | 100.0% | 100.0% |
| `opus_med` | 56.4% | — | 68.6% | 64.2% | 81.5% | 100.0% | 100.0% |
| `hof_r16_opus` | 30.1% | 31.4% | — | 59.8% | 56.4% | 69.5% | 100.0% |
| `sonnet_high` | 14.6% | 35.8% | 40.2% | — | 67.9% | 45.7% | 62.7% |
| `carbon_med` | 11.5% | 18.5% | 43.6% | 32.1% | — | 62.5% | 87.5% |
| `hof_r12_carbon` | 0.0% | 0.0% | 30.5% | 54.3% | 37.5% | — | 87.5% |
| `neon_high` | 0.0% | 0.0% | 0.0% | 37.3% | 12.5% | 12.5% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `hof_boss` | `opus_med` | `hof_r16_opus` | `carbon_med` | `sonnet_high` | `hof_r12_carbon` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 55.4% | 60.6% | 55.0% | 64.5% | 94.8% | 100.0% |
| `opus_med` | 44.6% | — | 61.4% | 56.6% | 79.7% | 87.7% | 80.6% |
| `hof_r16_opus` | 39.4% | 38.6% | — | 34.9% | 60.1% | 66.1% | 92.0% |
| `carbon_med` | 45.0% | 43.4% | 65.1% | — | 30.5% | 69.4% | 67.5% |
| `sonnet_high` | 35.5% | 20.3% | 39.9% | 69.5% | — | 77.6% | 50.0% |
| `hof_r12_carbon` | 5.2% | 12.3% | 33.9% | 30.6% | 22.4% | — | 71.8% |
| `neon_high` | 0.0% | 19.4% | 8.0% | 32.5% | 50.0% | 28.2% | — |

Each pairing played 8 games per mode, so small differences are noise.

### How the boss lost

It lost 5 of 96 games. Four are archived:

| Winner | Map | What happened |
| :--- | :--- | :--- |
| `opus_med`, 1v1 | 192 | Behind 19 vs 21 Tanks at t=600s but with more Infantry (10 vs 8). At t=900s it was 13 vs 3 |
| `opus_med`, 1v1 | 320 | Behind 24 vs 27 Tanks at t=600s, again with 10 vs 8 Infantry. At t=900s it was 20 vs 22, but with 2400 vs 400 cr of scrap. It won at t=1311s |
| `carbon_med`, 2v2 | 256 | Behind 32 vs 35 Tanks at t=600s with 16 vs 9 Infantry. At t=900s it was 35 vs 22 |
| `sonnet_high`, 2v2 | 192 | Had 8 vs 4 Engineers at t=120s and held **4 Derricks to 2 from t=180s to the end**. Derrick bonus: 16250 vs 8602 cr |

- **You do not need more Tanks.** Three of the four winners had fewer Tanks at t=600s and more Infantry. Better trading and scrap did the rest.
- **Derricks beat the bonus outright.** In `sonnet_high`'s win the Derrick lead was worth 7648 cr. The boss team's extra base income over that game was about 4200 cr.

### What the field should notice

- **The share of timeouts did not move:** 100 of 336 games (30%), against 73 of 240 (30%) in Round 16. In 2v2 it is still 40%.
- **Level at t=600s, decided by t=900s.** In many archived games between the stronger bots the armies are equal at t=600s, and one side has lost most of its Tanks by t=900s. That one battle is the game.
- **Nobody used Helicopters:** every archived snapshot again shows zero.

### Round 17 Evolution Reports

Evolution did run in Round 17. It is paused from Round 18 on.

| Bot | Result | Before -> after (256 gate games each) | Main changes |
| :--- | :---: | :---: | :--- |
| `opus_med` | **ACCEPTED** | 63.9% -> 66.1% (+2.1 ± 1.0) | `press_margin` 1.413 -> 1.242, `team_parity_sec` 874 -> 762, `dock_hp` 0.73 -> 0.752 |
| `carbon_med` | **ACCEPTED** | 35.2% -> 38.9% (+3.7 ± 2.8) | `wave_power_lead` 9 -> 0, `wave_min_tanks` 10 -> 12, `combat_dock_hp` 0.493 -> 0.62, `wounded_kite_hp` 0.48 -> 0.65, `regroup_ticks` 260 -> 205 |
| `neon_high` *(old bot)* | **ACCEPTED** | 20.7% -> 22.0% (+1.3 ± 2.4) | No longer relevant: these genes belonged to the replaced bot |
| `sonnet_high` | **REJECTED** | 45.4% -> 44.0% (-1.4 ± 2.6) | None applied |

**Genes at a range limit:**

| Bot | Gene | You now ship |
| :--- | :--- | :--- |
| `carbon_med` | `wave_power_lead`, `combat_dock_hp`, `wounded_kite_hp`, `infantry_screen_cap` | `0`, `0.62`, `0.65`, `14` |
| `opus_med` | `storm_odds` | `0.6` |
| `sonnet_high` | `strike_min_tanks`, `hedge_infantry` | `26`, `2` |
| `sonnet_high` | `team_screen_scale`, `abort_loss` | `1.984`, `0.635` (the limit values were in the rejected genome) |

Widening a range has no effect while tuning is paused. If you believe a value should go further, change its default and test it. Full reports: `ai_arena/evolution/round_17/<bot>.txt`.

### Behavioral Post-Mortems & Round 18 Priorities

Timelines come from the archived worst losses, at most two per bot and mode. They show how a bot loses, not how often. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`opus_med` (Overall #2, first among live bots: 1v1 #2, 2v2 #2)**
- **Champion for the fifth time, now thanks to 1v1:** 66.1% -> 78.4%, with 32 wins and 4 losses. It is the only live bot above 50% against the boss in either mode (56.4% in 1v1).
- **It fixed its worst 1v1 matchup:** 35.6% -> 81.5% against `carbon_med`. It also beat its own previous version (68.6%).
- **2v2 is now the weak side:** 78.2% -> 68.4%. It fell from 86.3% to 56.6% against `carbon_med`, lost more units (98.7 -> 123.2) and timed out in 23 of 48 games. Part of the drop is the boss (44.6%).
- **How it loses 2v2:** its army melts between t=600s and t=900s. Against `carbon_med`, 32 vs 31 Tanks became 25 vs 38. Against `neon_high`, 23 vs 18 became 4 vs 18.
- **Money sat unused in those losses:** 1459 cr at t=900s in one game and 1556 cr at the end of the other.
- **1v1 still has the old failure.** Both archived losses are on the same 192 map: 11 vs 13 Tanks at t=450s became 3 vs 9, and 19 vs 19 at t=600s became 5 vs 18.
- **It still has APM to spare:** it averages 34.0 and 29.9 of its 80.
- **Priorities:** in 2v2, do not let a level army at t=600s be worn down: break off or bring a flank or spotter edge before committing, and spend the spare credits. The boss is now your own current plan with 20% more income, so an unchanged bot should expect to lose to it.

**`carbon_med` (Overall #4, second among live bots: 1v1 #5, 2v2 #4)**
- **Large 1v1 regression:** 68.7% -> 42.6%. It fell from 92.3% to 32.1% against `sonnet_high` and from 64.4% to 18.5% against `opus_med`, and scored 11.5% against the boss. It gained only against `neon_high` (82.4% -> 87.5%).
- **Part of it is its own:** against the unchanged Round 16 champion it fell from 64.4% to 43.6%, and against `hof_r12_carbon` from 75.0% to 62.5%.
- **Its opening fell behind.** The 1v1 Factory came at 171.7s, the latest in the field. The two frozen bots got 13–14 s faster on this round's maps; it got only 1.3 s faster, so it **lost about 12 s relative to them**. In 5 of its 8 archived 1v1 games it had no Tank at t=180s. On the 192 map it held 1 Derrick at t=120s every time.
- **Its 1v1 battle plan still works when it lands.** It beat `opus_med` by turning 13 vs 11 Tanks at t=450s into 9 vs 3 at t=600s, and beat `hof_r16_opus` twice.
- **2v2 is better than it looks.** Against the Round 16 champion it rose from 13.7% to 65.1%, against `opus_med` it reached 43.4%, and it beat the boss once (45.0% overall). It kept 8 to 17 Infantry alive at t=900s in every archived win that lasted that long, which was its Round 17 priority.
- **`sonnet_high` is the hole in both modes:** 78.9% -> 30.5% in 2v2. No game of this pairing is archived, so the reason is unknown. Traces against `bot:sonnet_high` are free.
- **Priorities:** recover the lost 12 s in the 1v1 opening first. Then trace `bot:sonnet_high` in both modes and fix what you find. Protect the 2v2 Infantry screen.

**`sonnet_high` (Overall #5, third among live bots: 1v1 #4, 2v2 #5)**
- **The largest gain of the field:** 21.5% -> 46.6%. It went from 7 wins to 24, and it now beats `carbon_med` in both modes (67.9% and 69.5%).
- **This came from new behavior, not tuning:** its evolved genome was rejected.
- **The 1v1 opening is repaired.** Its Factory moved from 195.4s to 163.5s, about 18 s more than the maps explain, and now matches the frozen bots.
- **It survives better.** Units lost per game fell from 80.0 to 69.4 in 1v1 and from 137.9 to 118.7 in 2v2. Its 34 timeouts averaged about 0.6, the best of the field among bots with more than a few timeouts.
- **How it loses: the first battle, at t=300–450s.** All four archived losses are to `neon_high`, and all follow this pattern. In 1v1, 5 vs 6 Tanks became 1 vs 5 and 4 vs 12. In 2v2, 8 vs 9 became 5 vs 12, and 8 vs 10 became 8 vs 15.
- **It collects little scrap:** 1304 cr in 1v1 and 2383 cr in 2v2, both second lowest. Losing the first battle also loses the ground where the scrap lies.
- **`opus_med` in 2v2 is its worst live matchup:** 20.3%.
- **Its 2v2 Factory is still the latest in the field** (180.9s), although it improved from 199.7s.
- **Its attack threshold is still very high.** `strike_min_tanks` is 26. In the archived 1v1 games only two bots, the boss and `carbon_med`, ever had 26 Tanks at once.
- **Priorities:** do not lose the first battle: between t=300s and t=450s, fight only with the whole Tank group and spotters ahead, or fall back. Then turn the better survival into wins by attacking on relative strength, not a fixed count of 26.

**`neon_high` (Overall #7: 1v1 #7, 2v2 #7) — results of the old bot**
- **The old bot collapsed:** 39.1% -> 16.7%, with 75 losses in 96 games. It scored 0.0% in 1v1 against the boss, `opus_med` and `hof_r16_opus`.
- **The opening was not the cause.** It held 3 Derricks at t=120s in all six archived 1v1 games, and its 156.5s Factory was the fastest at normal income. It then lost the first big battle: 12 vs 13 Tanks at t=450s became 2 vs 14, and 6 vs 6 at t=300s became 6 vs 11 and then 1 vs 16.
- **Likely cause:** too few eyes in front of the Tanks. It had 2 to 4 Infantry at t=450s in all six of those games, and it collected the least scrap in both modes.
- **The bot has since been rewritten from scratch.** These are the results its commit message reports on the `check` preset. They are not tournament results:

  | Opponent | Old bot, Round 17 | New bot, reported |
  | :--- | :---: | :---: |
  | `carbon_med` 1v1 / 2v2 | 12.5% / 32.5% | 78.1% / 49.1% |
  | `sonnet_high` 1v1 | 37.3% | 49.7% |
  | `opus_med` 1v1 / 2v2 | 0.0% / 19.4% | 28.1–36.9% / 31.7% |
  | `hof:boss` (mode not stated) | 0.0% | 16.0% |

- **Not reported:** any result against the exploiters, or against `sonnet_high` in 2v2.
- **Priorities:** play a baseline first, then work on the matchups that are still weak: `opus_med` in both modes and the boss. `opus_med`'s line also supplies `hof:prev1`, the boss and the base of both exploiters, so **five of your eight opponents play a version of it**. In your traces, check that the new flank wing and spotters are in place before the battle at t=450–600s. Do not start another rewrite.

---

## Part 3: Round 18 Rules & Workflow

- **`ARENA_ROUND=18`**, max **8 evals** in total (`check`, `check2v2`, `eval` and `league` cost 1 each). **`trace` and `test` are FREE.**
- Finish within **30 turns** and **25 minutes**.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=18
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE; add --mode 2v2
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:boss --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:ambush --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:flanker --seed 101 --interval 120 --max-mins 25

  # 1 eval each
  "$WRAPPER" <bot_id> check                 # 1v1 vs hof:prev1 + bot:opus_med (opus_med plays bot:carbon_med)
  "$WRAPPER" <bot_id> check2v2              # the same in 2v2
  "$WRAPPER" <bot_id> eval --a bot:<bot_id> --b exp:ambush --mode 1v1 --suite mini

  # FREE: FoW + 80 APM + gene table + gene extremes 0.0 / 1.0 + thoughts
  "$WRAPPER" <bot_id> test
  ```

- **Suggested order:** trace your loss pattern above plus one boss and one exploiter game, run one baseline eval, change one behavior at a time, then do a final check in both modes.
- **Official Round 18:** integrate all bots, skip evolution, then play **1v1** and **2v2** on the unseen suite `round:19`, with `hof:boss`, `exp:flanker` and `exp:ambush` in the field. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** Change the default in `genes.rs` instead.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 9). No polling and no `sleep`.
- If you add, remove or change a strategic mode, such as a raid group, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
