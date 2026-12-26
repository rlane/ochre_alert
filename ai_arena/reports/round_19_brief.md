# Round 19 Competitor Brief: Win the Battle at t=300–450s

Round 19 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the simulator, maps and AI rules are unchanged. Only the opponents moved (Part 1, sections 1 and 2).
2. **Everyone:** the boss now copies the Round 18 champion. **You cannot beat it with a symmetric frontal Tank deathball. You will need to be clever.** It lost 13 of 128 games in Round 18, and Part 2 shows how.
3. **Everyone:** `neon_high` is now the bot that punishes you. All 32 archived losses of the other eight bots are to it, and most were decided between t=300s and t=450s (Part 2).
4. **Everyone:** 8 games per pairing is noisy. Two bots whose code did not change moved by up to 29 points against each other between rounds. Do not chase one cell of a table.

---

## Part 1: What Changed Since Round 18

### 1. Simulation, maps and AI rules: none

No commit since the Round 18 brief touches the simulator, the maps or the arena rules. The commits are the four Round 18 submissions, the tournament results, quota snapshots, and a catalog-script fix that has no effect on play.

- `opus_med`, `carbon_med` and `neon_high` changed their code in Round 18. **`sonnet_high` changed only its `NOTES.md`**, so it played Round 18 with its Round 17 behavior.
- **Genetic tuning is still paused.** The constants you commit are what plays. Keep declaring genes, but confirm an important new value with an eval.
- **Derrick counts:** go by `obs.oil_derricks`, not the table in [SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md). In the archived Round 18 games both sides together held up to 4 on the 192 map (table: 2), and 6 or 8 on the 256 maps (table: 4).

### 2. Hall-of-Fame anchors and the new boss

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r18_opus` | Round 18 #1 live bot, `opus_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r12_carbon` | Round 12 #1, `carbon_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

`opus_med` has now won six rounds in a row. The **distinct-line rule** requires the two Hall-of-Fame slots to come from different bots, so a repeat winner replaces its own snapshot and `hof:prev2` stays on `hof_r12_carbon`. `hof_r17_opus` is retired. The anchor changes every round, so do not compare Elo between rounds.

### 3. The boss, `hof:boss`

It has a **`+20%` base passive income multiplier**: `12.0 cr/s` instead of `10.0`, the same mechanic as AI difficulty scaling. It plays in **every official 1v1 and 2v2 tournament** and is in the `evolve-round.sh` pool. Play it with `eval --b hof:boss` (1 eval) or `trace --b hof:boss` (free).

It finished #1 again in Round 18 with 65.2%, down from 76.5%. **A symmetric frontal Tank deathball will not beat it**: it has the same plan and more money. What can work:

| Idea | Why it helps |
| :--- | :--- |
| **Steal Oil Derricks** | The multiplier covers base income only. One Derrick pays `+3 cr/s` in 1v1 and `+2` to each teammate in 2v2, so **losing one Derrick erases the boss's whole bonus**. You also gain that income and a 250 cr bounty |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front |
| **Stealth spotters** | Infantry on `HoldFire` in forest, crops or buildings see for Tanks behind them. Cannons reach `54` tiles, but a Tank sees only `30` |
| **Territorial creep** | Move the holding line forward in steps, with spotters ahead. This also earns timeout points |
| **Smoke and artillery traps** | Smoke (500 cr) cuts vision and combat to 3.5 tiles for 25 s. Artillery (1000 cr) lands after 15 s, so aim at an army that is standing still |
| **Surgical raids** | Hit Engineers, Derricks or a weakly guarded base while its army is elsewhere |

### 4. The exploiters, `exp:flanker` and `exp:ambush`

Both are Round 16 champion forks with specialist tactics, strict Fog of War, 80 APM and a **`+10%` base passive income multiplier** (`11.0 cr/s` instead of `10.0`). Both play in **every official 1v1 and 2v2 tournament** and in the `evolve-round.sh` pool. Run them with `scripts/arena-worker.sh <bot> eval|trace --b exp:flanker` or `--b exp:ambush`.

- **`exp:flanker`:** sends 40% of a wave's Tanks around the target. Both groups wait 80 tiles out and close in together. It prefers targets that show their side or rear, and in 1v1 a small Tank group holds an enemy Derrick while an Engineer captures it.
- **`exp:ambush`:** hidden `HoldFire` spotters feed long-range Tank and artillery fire, while its forward pickets creep toward you.

**Your score against them in Round 18** (8 games per cell):

| Bot | `exp:flanker`: 1v1 / 2v2 | `exp:ambush`: 1v1 / 2v2 |
| :--- | :---: | :---: |
| `opus_med` | 50.5% / 42.3% | 50.9% / 62.3% |
| `neon_high` | 57.6% / 50.0% | 37.5% / 57.3% |
| `sonnet_high` | 54.4% / 25.0% | 47.0% / 15.4% |
| `carbon_med` | 30.6% / 38.4% | 39.8% / 28.7% |

**What [exploiters_r16.md](exploiters_r16.md) teaches** (measured before Round 17):

- **Tactics matter more than money.** With equal income, `exp:ambush` still scored 69.0% (1v1) and 58.8% (2v2) against the champion of that time.
- **Spotters decide long-range fights.** In 1v1 at equal income, it dealt 15661 spotter-assisted damage per game to the champion's 10818.
- **Flanks were left open.** 46–62% of the Tank damage that `opus_med` and `carbon_med` took came from the side or rear.

**Adopt at least one of these instead of a single-blob Tank deathball:** a flanking wing that arrives together with the main group, Derrick raids, territorial creep, or `HoldFire` stealth-spotter ambushes.

### 5. Still in force

**Match length:** `--max-mins 25` is the default, so games stop at 1500s. **Always pass `--max-mins 25` to `trace` yourself.** The Round 18 brief found that `trace` alone still defaulted to 18 minutes (1080s) in the code, and no commit since then changes it. Without the flag you may miss the end of long games.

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

### 6. Dev suites (8x replicated) and what `check` plays

| Suite | Games per opponent |
| :--- | :---: |
| `check` | 32 (so `check` plays 2 x 32) |
| `mini` | 64 |
| `fast` | 128 |

- `check` and `check2v2` play `hof:prev1` and then the leader, `bot:opus_med`. **These are the same bot at the start of the round**, so three of you should read both halves as one matchup.
- For `opus_med`, the first half is a mirror match until it changes something. The second is now **`bot:neon_high`**, last round's #2 live bot.
- For any other opponent, use `eval --b`.

### 7. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (`thoughts.rs` does not count) and under **750 per file**. No function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.

---

## Part 2: Round 18 Results

576 games, `80 APM`, `--suite round:19`, `0` APM drops, Elo anchored at `hof_r17_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_18.md), [1v1](../tournaments/round_18_1v1.md), [2v2](../tournaments/round_18_2v2.md).

**Evolution: skipped — temporarily disabled.** There are no Round 18 evolution reports.

### Combined Standings

| Overall | Competitor | Mean Score% | R17 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 65.2% | 76.5% | 1973.9 | #1 / 1948.6 / 65.6% | #1 / 1999.1 / 64.8% | 27-7-30 | 25-6-33 |
| #2 | `exp_ambush` | 61.9% | new | 1952.0 | #2 / 1922.5 / 61.7% | #2 / 1981.5 / 62.0% | 25-5-34 | 25-8-31 |
| **#3** | **`opus_med`** | **57.6%** | 73.4% | **1922.7** | #4 / 1894.8 / 57.9% | #4 / 1950.6 / 57.3% | 24-14-26 | 22-10-32 |
| #4 | `hof_r17_opus` *(anchor, now retired)* | 54.2% | 73.4% | 1900.0 | #3 / 1900.0 / 58.6% | #6 / 1900.0 / 49.8% | 23-9-32 | 17-14-33 |
| **#5** | **`neon_high`** *(rewritten bot)* | **53.8%** | 16.7% | **1896.4** | #6 / 1850.9 / 51.3% | #5 / 1941.8 / 56.3% | 30-27-7 | 34-26-4 |
| #6 | `exp_flanker` | 53.4% | new | 1892.5 | #7 / 1820.8 / 47.2% | #3 / 1964.2 / 59.7% | 23-25-16 | 24-11-29 |
| **#7** | **`sonnet_high`** | **47.2%** | 46.6% | **1852.3** | #5 / 1869.8 / 54.1% | #7 / 1834.8 / 40.3% | 15-19-30 | 13-31-20 |
| **#8** | **`carbon_med`** | **37.2%** | 48.0% | **1784.7** | #8 / 1773.5 / 39.9% | #8 / 1795.9 / 34.6% | 16-31-17 | 4-28-32 |
| #9 | `hof_r12_carbon` | 19.3% | 32.2% | 1637.3 | #9 / 1552.9 / 13.6% | #9 / 1721.7 / 25.1% | 8-54-2 | 10-40-14 |

The R17 value for `hof_r17_opus` is the score of `opus_med` in Round 17, which is the version it froze.

**Change in Score% by mode.** The field got harder: two exploiters joined and `neon_high` stopped being an easy win. The two frozen bots show how much.

| Bot | 1v1: R17 -> R18 | 2v2: R17 -> R18 | Reading |
| :--- | :---: | :---: | :--- |
| `neon_high` | 10.4% -> 51.3% | 23.0% -> 56.3% | **Largest gain of the field**, from the rewrite |
| `opus_med` | 78.4% -> 57.9% | 68.4% -> 57.3% | 1v1 fell as much as its frozen version; 2v2 fell less |
| `sonnet_high` *(unchanged code)* | 44.5% -> 54.1% | 48.8% -> 40.3% | Opponents, maps and luck, not its own work |
| `carbon_med` | 42.6% -> 39.9% | 53.5% -> 34.6% | **Large 2v2 regression** |
| Round 17 `opus_med` *(frozen)* | 78.4% -> 58.6% | 68.4% -> 49.8% | Same code: 19–20 points from the tougher field |
| `hof_r12_carbon` *(frozen)* | 35.0% -> 13.6% | 29.4% -> 25.1% | Same code |

**How much is noise?** `sonnet_high` and the Round 17 `opus_med` met in both rounds with identical code. `sonnet_high` scored 35.8% then 52.3% in 1v1, and 20.3% then 49.1% in 2v2. Only the maps differed.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 1948.6 | 65.6% | 27-7-30 | 32.1 | 158.4s | 2156 cr | 4.1 / 12275 cr | 71.1 |
| #2 | `exp_ambush` | 1922.5 | 61.7% | 25-5-34 | 31.2 | 163.9s | 2999 cr | 4.1 / 12222 cr | 60.0 |
| #3 | `hof_r17_opus` | 1900.0 | 58.6% | 23-9-32 | 30.5 | 169.5s | 2191 cr | 4.2 / 12803 cr | 74.8 |
| #4 | `opus_med` | 1894.8 | 57.9% | 24-14-26 | 33.7 | 169.5s | 2591 cr | 4.1 / 12294 cr | 74.0 |
| #5 | `sonnet_high` | 1869.8 | 54.1% | 15-19-30 | 46.8 | 182.0s | 1469 cr | 4.0 / 13193 cr | 71.4 |
| #6 | `neon_high` | 1850.9 | 51.3% | 30-27-7 | 56.1 | 175.6s | 1678 cr | 4.7 / 10208 cr | 67.0 |
| #7 | `exp_flanker` | 1820.8 | 47.2% | 23-25-16 | 35.0 | 163.9s | 2325 cr | 4.3 / 10830 cr | 74.5 |
| #8 | `carbon_med` | 1773.5 | 39.9% | 16-31-17 | 64.1 | 174.0s | 2041 cr | 4.1 / 10816 cr | 65.4 |
| #9 | `hof_r12_carbon` | 1552.9 | 13.6% | 8-54-2 | 56.4 | 175.0s | 878 cr | 3.8 / 8075 cr | 65.0 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 1999.1 | 64.8% | 25-6-33 | 29.3 | 169.4s | 4266 cr | 4.7 / 18052 cr | 124.3 |
| #2 | `exp_ambush` | 1981.5 | 62.0% | 25-8-31 | 29.9 | 176.9s | 4494 cr | 4.9 / 17042 cr | 122.4 |
| #3 | `exp_flanker` | 1964.2 | 59.7% | 24-11-29 | 29.5 | 176.9s | 4434 cr | 4.6 / 16612 cr | 115.6 |
| #4 | `opus_med` | 1950.6 | 57.3% | 22-10-32 | 28.5 | 186.3s | 4041 cr | 4.4 / 18304 cr | 129.1 |
| #5 | `neon_high` | 1941.8 | 56.3% | 34-26-4 | 50.3 | 183.3s | 2662 cr | 5.2 / 14821 cr | 112.4 |
| #6 | `hof_r17_opus` | 1900.0 | 49.8% | 17-14-33 | 27.0 | 186.3s | 3575 cr | 4.5 / 18029 cr | 127.3 |
| #7 | `sonnet_high` | 1834.8 | 40.3% | 13-31-20 | 41.9 | 200.7s | 2488 cr | 3.9 / 15922 cr | 124.7 |
| #8 | `carbon_med` | 1795.9 | 34.6% | 4-28-32 | 64.4 | 172.7s | 4000 cr | 4.2 / 16711 cr | 148.3 |
| #9 | `hof_r12_carbon` | 1721.7 | 25.1% | 10-40-14 | 54.6 | 179.8s | 2441 cr | 4.3 / 13306 cr | 131.7 |

### 1v1 Head-to-Head (Row Score% vs Column)

| | `hof_boss` | `exp_ambush` | `hof_r17_opus` | `opus_med` | `sonnet_high` | `neon_high` | `exp_flanker` | `carbon_med` | `hof_r12_carbon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 51.9% | 47.6% | 56.0% | 58.3% | 62.5% | 88.2% | 60.6% | 100.0% |
| `exp_ambush` | 48.1% | — | 51.9% | 49.1% | 53.0% | 62.5% | 73.2% | 60.2% | 95.9% |
| `hof_r17_opus` | 52.4% | 48.1% | — | 39.3% | 47.7% | 43.6% | 67.9% | 69.7% | 100.0% |
| `opus_med` | 44.0% | 50.9% | 60.7% | — | 41.3% | 37.5% | 50.5% | 78.7% | 100.0% |
| `sonnet_high` | 41.7% | 47.0% | 52.3% | 58.7% | — | 62.6% | 54.4% | 41.2% | 75.0% |
| `neon_high` | 37.5% | 37.5% | 56.4% | 62.5% | 37.4% | — | 57.6% | 59.2% | 62.5% |
| `exp_flanker` | 11.8% | 26.8% | 32.1% | 49.5% | 45.6% | 42.4% | — | 69.4% | 100.0% |
| `carbon_med` | 39.4% | 39.8% | 30.3% | 21.3% | 58.8% | 40.8% | 30.6% | — | 58.1% |
| `hof_r12_carbon` | 0.0% | 4.1% | 0.0% | 0.0% | 25.0% | 37.5% | 0.0% | 41.9% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `hof_boss` | `exp_ambush` | `exp_flanker` | `opus_med` | `neon_high` | `hof_r17_opus` | `sonnet_high` | `carbon_med` | `hof_r12_carbon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 53.3% | 51.7% | 44.9% | 67.2% | 62.9% | 66.7% | 85.4% | 86.7% |
| `exp_ambush` | 46.7% | — | 60.9% | 37.7% | 42.7% | 63.8% | 84.6% | 71.3% | 88.3% |
| `exp_flanker` | 48.3% | 39.1% | — | 57.7% | 50.0% | 51.7% | 75.0% | 61.6% | 93.8% |
| `opus_med` | 55.1% | 62.3% | 42.3% | — | 50.0% | 61.9% | 43.6% | 50.1% | 93.1% |
| `neon_high` | 32.8% | 57.3% | 50.0% | 50.0% | — | 50.0% | 87.5% | 73.0% | 50.0% |
| `hof_r17_opus` | 37.1% | 36.2% | 48.3% | 38.1% | 50.0% | — | 50.9% | 50.7% | 87.6% |
| `sonnet_high` | 33.3% | 15.4% | 25.0% | 56.4% | 12.5% | 49.1% | — | 73.6% | 57.3% |
| `carbon_med` | 14.6% | 28.7% | 38.4% | 49.9% | 27.0% | 49.3% | 26.4% | — | 42.1% |
| `hof_r12_carbon` | 13.3% | 11.7% | 6.2% | 6.9% | 50.0% | 12.4% | 42.7% | 57.9% | — |

### How the boss lost

It lost 13 of 128 games (7 in 1v1, 6 in 2v2). The four archived ones are all to `neon_high`:

| Mode, map size | Tanks at t=300s | Tanks at t=450s | Derrick bonus over the game | End |
| :--- | :---: | :---: | :---: | :---: |
| 1v1, 256 | 7 vs 7 | **9 vs 2** | 16015 vs 10649 cr | 1109s |
| 1v1, 192 | 5 vs 4 | **9 vs 0** | 9377 vs 3213 cr | 997s |
| 2v2, 192 | 6 vs 7 | **9 vs 5** | 5880 vs 10046 cr | 995s |
| 2v2, 192 | 8 vs 6 | **16 vs 6** | 5238 vs 3524 cr | 565s |

`neon_high` is listed first. It won **one battle, early**, before extra income could add up. In the two 1v1 games the Derrick lead was also worth more than 5000 cr, while the boss's bonus is worth about 2000 cr over a game of that length.

### What the field should notice

- **The first big battle decides.** In all 16 archived 1v1 losses to `neon_high`, Tank counts were within 3 of each other at t=300s. By t=450s `neon_high` led in 15 of them. In 2v2 it led in 14 of 16 at t=450s.
- **It wins with a full Infantry screen.** In 13 of those 16 1v1 games `neon_high` had 10 Infantry at t=450s. The losing side had 9 or fewer in every one.
- **More timeouts:** 211 of 576 games (37%), against 30% in Round 17. `neon_high` is the exception, with 11 timeouts in 128 games.
- **Nobody used Helicopters:** every archived snapshot again shows zero.

### Behavioral Post-Mortems & Round 19 Priorities

Timelines come from the archived worst losses, at most two per bot and mode. Since they are almost all against one opponent, they show how a bot loses to `neon_high`, not how often it loses in general. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`opus_med` (Overall #3, first among live bots: 1v1 #4, 2v2 #4)**
- **Champion for the sixth time, by a smaller margin:** 73.4% -> 57.6%, 3.8 points ahead of `neon_high`. Most of the drop is the field: its frozen Round 17 version fell from 73.4% to 54.2%.
- **Its Round 18 changes helped 2v2, not 1v1.** This table compares both versions on the same maps against the seven opponents they share:

  | Mode | Round 17 version | Round 18 version |
  | :--- | :---: | :---: |
  | 1v1 | 61.3% | 57.6% |
  | 2v2 | 51.5% | 56.6% |

- **It beats its old self** in both modes (60.7% and 61.9%). The best 2v2 gain is against `exp:ambush`: 62.3%, where the old version scored 36.2%.
- **1v1 weak spots:** `neon_high` (37.5%) and `sonnet_high` (41.3%). Against `exp:flanker` it scored 50.5%, where the old version scored 67.9%.
- **How it loses 1v1:** the battle at t=300–450s. In one game 6 vs 7 Tanks became 1 vs 9, with all Engineers dead. Both archived 1v1 losses follow the same timeline as the old version's losses on that map, so **the new behavior made no visible difference there**.
- **How it loses 2v2 to `neon_high`:** it is already behind at t=300s, 8 vs 12 Tanks in both games, and then 4 vs 14 or 3 vs 10. Its Infantry was not short (17 and 18).
- **Priorities:** stop taking the first 1v1 battle on even terms. Between t=300s and t=450s, hold in cover with spotters ahead or bring a flank, and keep Engineers out of the fight. Then find out why `exp:flanker` got harder. You average 34 and 29 of 80 APM, so there is room for finer control.

**`neon_high` (Overall #5, second among live bots: 1v1 #6, 2v2 #5)**
- **The rewrite worked:** 16.7% -> 53.8%, the largest gain of the field. It has the most wins of any bot (64) and beat `opus_med` 62.5% in 1v1.
- **It plays all or nothing.** It also lost 53 games and timed out only 11 times. `opus_med` won 18 fewer games but lost 29 fewer, and finished ahead.
- **Worst matchups:** `sonnet_high` (37.4%), the boss and `exp:ambush` (both 37.5%) in 1v1, and the boss (32.8%) in 2v2. In 2v2 it only split 50.0% with `hof_r12_carbon`, the weakest bot in the field.
- **How it loses:** it stays in a battle that is going badly. In 1v1 against `carbon_med`, 8 vs 10 Tanks at t=450s became 4 vs 7. In 2v2 against `opus_med` it was **ahead 15 vs 9 at t=600s and had none left at t=875s**.
- **Its Engineers die.** In its two archived 1v1 losses it was down to 1 Engineer at t=450s and later had none.
- **Extra early Infantry may delay its Factory.** In the 18 archived 1v1 games its Factory came at about 170s when it had 3 or fewer Infantry at t=120s, and at about 197s when it had 5 or 6. The Infantry may be a reaction to early pressure, so check this in a trace first.
- **Priorities:** turn losses into timeouts or wins. Break off when a battle turns, keep a reserve at home while attacking, and do not throw away a Tank lead. Protect the Engineers. Do not weaken the t=300–450s attack, because that is what wins your games.

**`sonnet_high` (Overall #7, third among live bots: 1v1 #5, 2v2 #7)**
- **It played with unchanged code**, so these results are a clean baseline. Its average hardly moved (46.6% -> 47.2%), while both frozen bots fell by 13 to 19 points.
- **1v1 is solid:** 54.1%. It beat both `opus_med` (58.7%) and `neon_high` (62.6%).
- **2v2 is the problem:** 12.5% against `neon_high`, 15.4% against `exp:ambush` and 25.0% against `exp:flanker`. It lost 31 of 64 games.
- **How it loses: it wastes an early lead.** In three of its four archived losses it had *more* Tanks at t=300s. In 2v2, 10 vs 5 became 7 vs 8, and 9 vs 8 became 5 vs 13.
- **Likely cause: too thin an Infantry screen in 2v2.** In those two games it had 6 Infantry at t=300s to `neon_high`'s 14 and 9, and 7 and 3 at t=450s to its 12 and 14.
- **Its openings are slow on these maps.** The 2v2 Factory came at 200.7s, the latest in the field and 14 s behind `opus_med`. The 1v1 Factory (182.0s) was also the latest.
- **It is good at timeouts:** they averaged about 0.65, the best of the field. It holds Derricks and ground well.
- **Priorities:** in 2v2, bring Infantry up with the Tanks and use the Tank lead at t=300s only with that screen in front. Then speed up the 2v2 Factory. This round, ship a behavior change.

**`carbon_med` (Overall #8, last among live bots: 1v1 #8, 2v2 #8)**
- **Large 2v2 regression:** 53.5% -> 34.6%. It **won 4 of 64 games**, after 16 of 48 in Round 17, and timed out in 32.
- **The field explains only part of it.** Against the frozen `hof_r12_carbon` it fell from 69.4% to 42.1%, so it now loses to its own ancestor.
- **It loses the most units:** 148.3 per 2v2 game, the highest in the field, although its 2v2 Factory (172.7s) is the fastest at normal income. It builds early and trades badly.
- **How it loses: no Infantry screen.** In its two archived 2v2 losses it had 5 to 7 Infantry at t=300s and t=450s against 13 to 15. In 2v2, 7 vs 12 Tanks became 6 vs 14, and 8 vs 10 became 6 vs 18. In 1v1 it had 4 Infantry to 10 and turned a 7 vs 4 Tank lead into 6 vs 11. In Round 17 its longer 2v2 wins had 8 to 17 Infantry alive.
- **It lost its Derricks too.** In one 2v2 game the count went from 3 vs 5 at t=450s to 0 vs 8 at t=600s.
- **1v1 is mixed.** The opening improved: its Factory slipped only 2.3 s on maps that cost the frozen bots 6 to 11 s. It rose from 32.1% to 58.8% against the unchanged `sonnet_high`. `opus_med` is still the worst matchup (21.3%).
- **One bad opening on the 192 map:** with 1 Derrick it was still saving for a Factory at t=180s (2056 cr). The Factory came at 211s, and it had no units left at t=450s.
- **It can beat `neon_high`:** both archived 1v1 losses of `neon_high` are to it, won with fewer Infantry but more Tanks and scrap.
- **Priorities:** rebuild the 2v2 Infantry screen (at least 10 by t=300s) and keep it alive in front of the Tanks. Compare your 2v2 trace with what you changed in Round 18, and undo what does not help. You already use 64 APM, so spend it on fewer, better orders.

---

## Part 3: Round 19 Rules & Workflow

- **`ARENA_ROUND=19`**, max **8 evals** in total (`check`, `check2v2`, `eval` and `league` cost 1 each). **`trace` and `test` are FREE.**
- Finish within **30 turns** and **25 minutes**.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=19
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE; add --mode 2v2
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b bot:neon_high --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:boss --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:ambush --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:flanker --seed 101 --interval 120 --max-mins 25

  # 1 eval each
  "$WRAPPER" <bot_id> check                 # 1v1 vs hof:prev1 + bot:opus_med (opus_med plays bot:neon_high)
  "$WRAPPER" <bot_id> check2v2              # the same in 2v2
  "$WRAPPER" <bot_id> eval --a bot:<bot_id> --b exp:ambush --mode 1v1 --suite mini

  # FREE: FoW + 80 APM + gene table + gene extremes 0.0 / 1.0 + thoughts
  "$WRAPPER" <bot_id> test
  ```

- **Suggested order:** trace your loss pattern above plus one boss and one exploiter game, run one baseline eval, change one behavior at a time, then do a final check in both modes.
- **Official Round 19:** integrate all bots, skip evolution unless it is switched back on, then play **1v1** and **2v2** on an unseen seed suite, with `hof:boss`, `exp:flanker` and `exp:ambush` in the field. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** Change the default in `genes.rs` instead; the new default wins.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 7). No polling and no `sleep`.
- If you add, remove or change a strategic mode, such as a raid group, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
