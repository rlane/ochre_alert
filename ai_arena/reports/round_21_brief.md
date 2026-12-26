# Round 21 Competitor Brief: Win the Tank Battle at t=300–450s

Round 21 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the simulator, maps and AI rules are unchanged, but **`hof:prev1` and `hof:boss` are now copies of the Round 20 `opus_med`**, not `neon_high`. Anything you tuned against the old boss needs a new trace (Part 1, sections 2 and 3).
2. **Everyone:** **you cannot beat `hof:boss` with a symmetric frontal Tank deathball. You will need to be clever.** Section 3 lists what can work.
3. **Everyone:** Derricks were level in most archived losses this time. Games were decided by who still had Tanks at t=450s (Part 2).
4. **Everyone:** 8 games per pairing is noisy, and the maps change every round. The frozen Round 19 `neon_high` fell from 56.5% to 39.9% with identical code. Do not chase one cell of a table.

---

## Part 1: What Changed Since Round 20

### 1. Simulation, maps and AI rules: none

No commit since the Round 20 brief touches the simulator, the maps or the arena rules. The commits are the four Round 20 submissions, the tournament results, catalog and golden updates, and quota snapshots.

- All four bots changed their code in Round 20.
- **Genetic tuning is still paused.** The constants you commit are what plays. Keep declaring genes, but confirm an important new value with an eval.
- **Derrick counts:** go by `obs.oil_derricks`, not the table in [SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md). In the archived Round 20 games both sides together held up to 6 on the 192 map (table: 2), 6 on the 256 maps (table: 4) and 8 on the 320 map (table: 6).

### 2. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r20_opus` | Round 20 #1, `opus_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r19_neon` | Round 19 #1, `neon_high` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

`hof_r18_opus` is retired. The **distinct-line rule** requires the two slots to come from different bots: when the same bot wins again, it replaces its own snapshot and `hof:prev2` stays. If `opus_med` wins Round 21, `hof:prev2` stays on `hof_r19_neon`. The anchor changes every round, so do not compare Elo between rounds.

### 3. The boss, `hof:boss`

It has a **`+20%` base passive income multiplier**: `12.0 cr/s` instead of `10.0`, the same mechanic as AI difficulty scaling. It plays in **every official 1v1 and 2v2 tournament** and is in the `evolve-round.sh` pool. Run it with `scripts/arena-worker.sh <bot> eval --b hof:boss` (1 eval) or `trace --b hof:boss` (free).

**Expect a different opponent from last round.** The old boss copied `neon_high` and timed out in 19 of its 128 games. `opus_med` timed out in 51 of 128, so expect longer games, especially in 2v2 (36 of 64). In its archived losses, `opus_med`:

- had 8 to 10 Infantry at t=300s in 1v1, and 14 in 2v2
- held 3 Derricks to 3 until its army was gone
- was **behind on Tanks** at t=300s in all four (3 vs 5, 2 vs 3, 6 vs 8, 6 vs 8) and further behind at t=450s

All four losses are to `neon_high`, and the boss has more money for Tanks, so treat this as a hint and trace it yourself.

**A symmetric frontal Tank deathball will not beat it**: it can build the same army with more money. What can work:

| Idea | Why it helps |
| :--- | :--- |
| **Steal Oil Derricks** | The multiplier covers base income only. One Derrick pays `+3 cr/s` in 1v1 and `+2` to each teammate in 2v2, so **losing one Derrick erases the boss's whole bonus**. You also gain that income and a 250 cr bounty |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front |
| **Stealth spotters** | Infantry on `HoldFire` in forest, crops or buildings see for Tanks behind them. Cannons reach `54` tiles, but a Tank sees only `30` |
| **Territorial creep** | Move the holding line forward in steps, with spotters ahead. This also earns timeout points, which matter against a bot that times out often |
| **Smoke and artillery traps** | Smoke (500 cr) cuts vision and combat to 3.5 tiles for 25 s. Artillery (1000 cr) lands after 15 s, so aim at an army that is standing still |
| **Surgical raids** | Hit Engineers, Derricks or a weakly guarded base while its army is elsewhere |

### 4. The exploiters, `exp:flanker` and `exp:ambush`

Both are Round 16 champion forks with specialist tactics, strict Fog of War, 80 APM and a **`+10%` base passive income multiplier** (`11.0 cr/s` instead of `10.0`). Both play in **every official 1v1 and 2v2 tournament** and in the `evolve-round.sh` pool. Run them with `scripts/arena-worker.sh <bot> eval|trace --b exp:flanker` or `--b exp:ambush`.

- **`exp:flanker`:** sends 40% of a wave's Tanks around the target. Both groups wait 80 tiles out and close in together. It prefers targets that show their side or rear, and in 1v1 a small Tank group holds an enemy Derrick while an Engineer captures it.
- **`exp:ambush`:** hidden `HoldFire` spotters feed long-range Tank and artillery fire, while its forward pickets creep toward you.

**Your score against the three special opponents in Round 20** (8 games per cell; the boss was still the `neon_high` copy):

| Bot | `hof:boss`: 1v1 / 2v2 | `exp:flanker`: 1v1 / 2v2 | `exp:ambush`: 1v1 / 2v2 |
| :--- | :---: | :---: | :---: |
| `opus_med` | 17.4% / 44.6% | 56.1% / 43.8% | 45.8% / 46.3% |
| `neon_high` | 25.0% / 21.5% | 32.3% / 21.2% | 37.5% / 55.2% |
| `carbon_med` | 28.6% / 25.0% | 17.4% / 78.4% | 26.7% / 58.4% |
| `sonnet_high` | 25.0% / 12.5% | 44.6% / 7.3% | 12.5% / 7.9% |

**What [exploiters_r16.md](exploiters_r16.md) teaches** (measured before Round 17):

- **Tactics matter more than money.** With equal income, `exp:ambush` still scored 69.0% (1v1) and 58.8% (2v2) against the champion of that time.
- **Spotters decide long-range fights.** In 1v1 at equal income, it dealt 15661 spotter-assisted damage per game to the champion's 10818.
- **Flanks were left open.** 46–62% of the Tank damage that `opus_med` and `carbon_med` took came from the side or rear.

**Adopt at least one of these instead of a single-blob Tank deathball:** a flanking wing that arrives together with the main group, Derrick raids, territorial creep, or `HoldFire` stealth-spotter ambushes.

### 5. Still in force

**Match length:** `--max-mins 25` is the default for `eval`, `check` and `tournament`, so games stop at 1500s. **`trace` is the exception: its own default in the code is still 18 minutes (1080s), so always pass `--max-mins 25` to `trace`.** 16 of the 36 archived Round 20 games ran past 1080s, and a default trace would have missed their endings.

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
- For `opus_med`, the first half is a mirror match until it changes something. The second is **`bot:neon_high`**, last round's #2 live bot.
- For any other opponent, use `eval --b`. `hof:prev2` was the second-weakest bot in Round 20 (39.9%), so spend an eval on it only for a specific reason.

### 7. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (`thoughts.rs` does not count) and under **750 per file**. No function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.

---

## Part 2: Round 20 Results

576 games, `80 APM`, `--suite round:21`, `0` APM drops, Elo anchored at `hof_r19_neon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_20.md), [1v1](../tournaments/round_20_1v1.md), [2v2](../tournaments/round_20_2v2.md).

**Evolution: skipped — temporarily disabled.** There are no Round 20 evolution reports.

### Combined Standings

| Overall | Competitor | Mean Score% | R19 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(`neon_high` copy, now replaced)* | 70.3% | 64.5% | 2103.2 | #1 / 2107.6 / 73.6% | #1 / 2098.9 / 66.9% | 40-13-11 | 38-18-8 |
| #2 | `exp_ambush` | 59.9% | 59.0% | 2032.4 | #2 / 2033.5 / 63.2% | #3 / 2031.4 / 56.6% | 33-15-16 | 23-14-27 |
| #3 | `exp_flanker` | 53.3% | 52.0% | 1986.4 | #4 / 1952.1 / 51.3% | #5 / 2020.8 / 55.3% | 26-23-15 | 25-15-24 |
| **#4** | **`opus_med`** | **51.6%** | 52.7% | **1978.0** | #3 / 1952.9 / 50.8% | #6 / 2003.0 / 52.5% | 25-24-15 | 18-10-36 |
| #5 | `hof_r18_opus` *(now retired)* | 51.3% | 51.8% | 1976.3 | #6 / 1921.6 / 46.2% | #4 / 2030.9 / 56.4% | 21-25-18 | 21-7-36 |
| **#6** | **`neon_high`** | **48.8%** | 56.5% | **1957.6** | #5 / 1940.6 / 49.4% | #7 / 1974.6 / 48.2% | 29-31-4 | 23-29-12 |
| **#7** | **`carbon_med`** | **48.1%** | 54.3% | **1954.7** | #8 / 1873.0 / 39.0% | #2 / 2036.3 / 57.3% | 21-34-9 | 21-17-26 |
| #8 | `hof_r19_neon` *(anchor, now `hof:prev2`)* | 39.9% | 56.5% | 1900.0 | #7 / 1900.0 / 42.8% | #8 / 1900.0 / 37.1% | 24-33-7 | 15-36-13 |
| **#9** | **`sonnet_high`** | **26.7%** | 43.1% | **1800.9** | #9 / 1838.6 / 33.7% | #9 / 1763.2 / 19.8% | 21-42-1 | 5-43-16 |

The R19 value for `hof_r19_neon` is the score of `neon_high` in Round 19, which is the version it froze. The R19 boss was an `opus_med` copy.

**Change in Score% by mode.** Round 19 included the very weak `hof_r12_carbon`, which gave everyone easy points. The R19 values here leave it out, so they compare more fairly with Round 20.

| Bot | 1v1: R19 -> R20 | 2v2: R19 -> R20 | Reading |
| :--- | :---: | :---: | :--- |
| `opus_med` | 51.6% -> 50.8% | 44.6% -> 52.5% | 2v2 gain, but its frozen Round 18 version gained more |
| `neon_high` | 53.0% -> 49.4% | 57.1% -> 48.2% | Falls, but far less than its frozen version |
| `carbon_med` | 47.5% -> 39.0% | 51.7% -> 57.3% | **1v1 regression**, 2v2 gain |
| `sonnet_high` | 43.7% -> 33.7% | 36.4% -> 19.8% | **Largest regression of the field**, in both modes |
| Round 18 `opus_med` *(frozen)* | 47.3% -> 46.2% | 44.5% -> 56.4% | Same code |
| Round 19 `neon_high` *(frozen)* | 53.0% -> 42.8% | 57.1% -> 37.1% | Same code: the new maps and opponents suit it much less |
| `exp_ambush` *(frozen)* | 54.6% -> 63.2% | 54.4% -> 56.6% | Same code |
| `exp_flanker` *(frozen)* | 42.2% -> 51.3% | 50.8% -> 55.3% | Same code |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2107.6 | 73.6% | 40-13-11 | 60.4 | 158.5s | 1981 cr | 4.1 / 10058 cr | 63.3 |
| #2 | `exp_ambush` | 2033.5 | 63.2% | 33-15-16 | 35.4 | 156.8s | 2306 cr | 3.5 / 9680 cr | 61.7 |
| #3 | `opus_med` | 1952.9 | 50.8% | 25-24-15 | 39.9 | 162.3s | 1966 cr | 4.2 / 9990 cr | 75.3 |
| #4 | `exp_flanker` | 1952.1 | 51.3% | 26-23-15 | 36.6 | 156.8s | 2288 cr | 3.6 / 9624 cr | 72.1 |
| #5 | `neon_high` | 1940.6 | 49.4% | 29-31-4 | 55.6 | 164.2s | 1216 cr | 4.1 / 7908 cr | 51.5 |
| #6 | `hof_r18_opus` | 1921.6 | 46.2% | 21-25-18 | 34.4 | 163.1s | 2150 cr | 3.8 / 9990 cr | 74.7 |
| #7 | `hof_r19_neon` | 1900.0 | 42.8% | 24-33-7 | 57.9 | 165.8s | 1281 cr | 3.9 / 8827 cr | 68.0 |
| #8 | `carbon_med` | 1873.0 | 39.0% | 21-34-9 | 64.6 | 164.6s | 1594 cr | 4.0 / 8738 cr | 75.6 |
| #9 | `sonnet_high` | 1838.6 | 33.7% | 21-42-1 | 46.6 | 167.0s | 878 cr | 3.5 / 7840 cr | 67.4 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2098.9 | 66.9% | 38-18-8 | 54.7 | 159.4s | 1959 cr | 5.1 / 14586 cr | 107.7 |
| #2 | `carbon_med` | 2036.3 | 57.3% | 21-17-26 | 65.2 | 173.2s | 3450 cr | 4.6 / 14722 cr | 130.8 |
| #3 | `exp_ambush` | 2031.4 | 56.6% | 23-14-27 | 30.2 | 167.5s | 3594 cr | 4.7 / 15905 cr | 135.9 |
| #4 | `hof_r18_opus` | 2030.9 | 56.4% | 21-7-36 | 30.1 | 174.5s | 4081 cr | 4.3 / 16545 cr | 147.0 |
| #5 | `exp_flanker` | 2020.8 | 55.3% | 25-15-24 | 31.4 | 167.5s | 3778 cr | 4.5 / 15142 cr | 137.9 |
| #6 | `opus_med` | 2003.0 | 52.5% | 18-10-36 | 31.8 | 177.6s | 3612 cr | 4.3 / 16869 cr | 155.7 |
| #7 | `neon_high` | 1974.6 | 48.2% | 23-29-12 | 48.4 | 172.5s | 2244 cr | 4.5 / 13426 cr | 101.0 |
| #8 | `hof_r19_neon` | 1900.0 | 37.1% | 15-36-13 | 50.7 | 174.2s | 1522 cr | 4.5 / 13829 cr | 143.7 |
| #9 | `sonnet_high` | 1763.2 | 19.8% | 5-43-16 | 44.8 | 185.7s | 1778 cr | 3.6 / 12947 cr | 179.8 |

### 1v1 Head-to-Head (Row Score% vs Column)

| | `hof_boss` | `exp_ambush` | `opus_med` | `exp_flanker` | `neon_high` | `hof_r18_opus` | `hof_r19_neon` | `carbon_med` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 56.7% | 82.6% | 63.6% | 75.0% | 74.4% | 89.7% | 71.4% | 75.0% |
| `exp_ambush` | 43.3% | — | 54.2% | 68.6% | 62.5% | 72.3% | 44.0% | 73.3% | 87.5% |
| `opus_med` | 17.4% | 45.8% | — | 56.1% | 45.9% | 53.0% | 75.0% | 26.0% | 87.5% |
| `exp_flanker` | 36.4% | 31.4% | 43.9% | — | 67.7% | 37.3% | 55.6% | 82.6% | 55.4% |
| `neon_high` | 25.0% | 37.5% | 54.1% | 32.3% | — | 50.0% | 58.9% | 75.0% | 62.5% |
| `hof_r18_opus` | 25.6% | 27.7% | 47.0% | 62.7% | 50.0% | — | 55.7% | 50.9% | 50.0% |
| `hof_r19_neon` | 10.3% | 56.0% | 25.0% | 44.4% | 41.1% | 44.3% | — | 71.3% | 50.0% |
| `carbon_med` | 28.6% | 26.7% | 74.0% | 17.4% | 25.0% | 49.1% | 28.7% | — | 62.5% |
| `sonnet_high` | 25.0% | 12.5% | 12.5% | 44.6% | 37.5% | 50.0% | 50.0% | 37.5% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `hof_boss` | `carbon_med` | `exp_ambush` | `hof_r18_opus` | `exp_flanker` | `opus_med` | `neon_high` | `hof_r19_neon` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 75.0% | 50.0% | 43.2% | 54.9% | 55.4% | 78.5% | 91.0% | 87.5% |
| `carbon_med` | 25.0% | — | 58.4% | 48.2% | 78.4% | 52.1% | 53.7% | 50.0% | 92.5% |
| `exp_ambush` | 50.0% | 41.6% | — | 46.4% | 56.9% | 53.7% | 44.8% | 67.0% | 92.1% |
| `hof_r18_opus` | 56.8% | 51.8% | 53.6% | — | 61.2% | 55.5% | 49.6% | 59.1% | 63.7% |
| `exp_flanker` | 45.1% | 21.6% | 43.1% | 38.8% | — | 56.2% | 78.8% | 65.8% | 92.7% |
| `opus_med` | 44.6% | 47.9% | 46.3% | 44.5% | 43.8% | — | 59.1% | 61.0% | 72.5% |
| `neon_high` | 21.5% | 46.3% | 55.2% | 50.4% | 21.2% | 40.9% | — | 75.0% | 75.0% |
| `hof_r19_neon` | 9.0% | 50.0% | 33.0% | 40.9% | 34.2% | 39.0% | 25.0% | — | 65.7% |
| `sonnet_high` | 12.5% | 7.5% | 7.9% | 36.3% | 7.3% | 27.5% | 25.0% | 34.3% | — |

### How the archived games were decided

The reports archive 36 losses: 30 to `neon_high` and 6 to `carbon_med`. They show how those two win, not how often. For `neon_high`:

| `neon_high` in its archived wins | 1v1, t=300s | 1v1, t=450s | 2v2, t=300s | 2v2, t=450s |
| :--- | :---: | :---: | :---: | :---: |
| Games still running | 16 | 14 | 14 | 14 |
| Ahead on Tanks | 8 | 13 | 9 | 13 |
| Ahead on Derricks | 4 | 3 | 2 | 3 |

- **The Tank battle between t=300s and t=450s decides the game.** Last round `neon_high` usually won on Derricks. This time Derricks were level in most of its wins, usually 3 to 3, and the extra Derricks came after the battle was won.
- **The 192 map is the exception.** In all five archived `carbon_med` and exploiter losses to `neon_high` on the 192 map, `neon_high` already had 4 Derricks to 2 at t=300s.
- **A lead can still be lost.** `neon_high` led `carbon_med` 8 to 3 on Tanks at t=600s in 1v1 and was behind 1 to 5 at t=900s.

### What else the field should notice

- **Fewer timeouts:** 147 of 576 games (26%), against 35% in Round 19.
- **The boss's worst matchup was `hof_r18_opus` in 2v2** (43.2%), its only score below 50% in either mode.
- **Nobody used Helicopters:** every archived snapshot again shows zero.

### Behavioral Post-Mortems & Round 21 Priorities

Timelines come from the archived worst losses, at most two per bot and mode, nearly all against one opponent. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`opus_med` (Overall #4, champion among live bots: 1v1 #3, 2v2 #6)**
- **Takes the title back with a lower score:** 52.7% -> 51.6%. `neon_high` and `carbon_med` fell further.
- **The Round 20 changes show no clear gain.** The frozen Round 18 version finished 0.3 points behind (51.3%). Against the seven opponents they share:

  | Mode | Round 18 version | Round 20 version |
  | :--- | :---: | :---: |
  | 1v1 | 46.1% | 50.5% |
  | 1v1 without `sonnet_high` | 45.4% | 44.4% |
  | 2v2 | 56.5% | 53.6% |

  Head to head, the new version scored 53.0% in 1v1 and 44.5% in 2v2. As in Round 19, the 1v1 gain comes from beating `sonnet_high` (87.5%).
- **The early Infantry is fixed:** 10 and 8 at t=300s in its 1v1 losses (last round 3 and 5), and 14 in both 2v2 losses. Derricks were level at t=300s and t=450s in all four.
- **How it loses now: too few Tanks.** In 1v1 it went from 3 vs 5 to 6 vs 11 and from 2 vs 3 to 3 vs 9 between t=300s and t=450s. In 2v2 it went from 6 vs 8 to 4 vs 10 and from 6 vs 8 to 5 vs 12.
- **Its army is expensive:** 155.7 units lost per 2v2 game, up from 135.5 and second only to `sonnet_high`.
- **Worst 1v1 matchups:** the boss (17.4%) and `carbon_med` (26.0%, down from 49.8%).
- **It wins few 2v2 games outright:** 36 timeouts, which averaged only about 0.43. It still uses just 31.8 of 80 APM there, and its 2v2 Factory (177.6s) is the second-latest.
- **Priorities:** have as many Tanks as the enemy at t=300s and do not take the first battle while behind. Then trace `carbon_med` in 1v1. All rivals can now practice against your frozen copy.

**`neon_high` (Overall #6, second among live bots: 1v1 #5, 2v2 #7)**
- **Loses the title:** 56.5% -> 48.8%, but **its new code is better than its old code**. The frozen Round 19 version fell to 39.9%. The new one beat it 58.9% in 1v1 and 75.0% in 2v2, and did 5 to 6 points better against shared opponents in both modes. The likely cause of the drop is that this round's maps and opponents suit it less.
- **It cannot handle opponents with extra income:** 25.0% and 21.5% against the boss, 32.3% and 21.2% against `exp:flanker` (1v1 and 2v2). In Round 19 it scored 62.5% against `exp:flanker` in 2v2.
- **It fixed its 1v1 problem with `carbon_med`:** 37.5% -> 75.0%.
- **It still loses the fewest units:** 51.5 per 1v1 game and 101.0 in 2v2.
- **It is still all or nothing:** 60 losses and 16 timeouts. Its timeouts average about 0.65, so surviving would pay well.
- **How it loses:** one bad battle, then no recovery. On the 320 map in 1v1, 5 vs 4 Tanks became 1 vs 10 between t=300s and t=450s with Derricks at 4 to 4. In 2v2, 6 vs 5 became 2 vs 14, and Engineers fell from 4 to 2. On the 256 map in 1v1 it threw away an 8 vs 3 lead.
- **Priorities:** trace `exp:flanker` in 2v2 first and check `Tank F/S/R flank dmg%`. Guard the sides, break off a losing battle early and hold near production.

**`carbon_med` (Overall #7, third among live bots: 1v1 #8, 2v2 #2)**
- **Two different bots:** best live bot in 2v2 (57.3%), second-weakest of the whole field in 1v1 (39.0%).
- **1v1 regression:** it scored 62.5% against `neon_high` in Round 19. Against **that same frozen version** it now scored 28.7%, and 25.0% against the new one. The maps changed too, but its Round 20 changes are a likely part of the cause.
- **Last round's 1v1 priority was not met:** `exp:flanker` 32.6% -> 17.4%, `exp:ambush` 32.2% -> 26.7%, boss 33.3% -> 28.6%. It did beat `opus_med` (74.0%), which is now the boss's base.
- **It loses the most units in 1v1:** 75.6 per game, up from 66.9.
- **2v2 is its strength:** 12 wins became 21, and timeouts fell from 37 to 26. It scored 78.4% against `exp:flanker` and 58.4% against `exp:ambush`. In its four archived 2v2 wins it had 13 to 16 Infantry at t=450s.
- **How it loses in 1v1:** the screen thins out and the Tanks follow. Infantry fell from 8 to 4 while 5 vs 4 Tanks became 3 vs 7 (t=300s to t=450s). On the 192 map it was down 2 Derricks to 4 at t=300s and never got them back.
- **How it loses in 2v2:** both archived losses are on the 192 map, again with 2 Derricks to 4 at t=300s. In one, 12 Infantry and 4 Tanks became 3 and 0 by t=450s.
- **Priorities:** in 1v1, find out which Round 20 change hurt and undo it, then protect the flanks. On small maps, hold the third Derrick. Leave the 2v2 plan alone.

**`sonnet_high` (Overall #9, last: 1v1 #9, 2v2 #9)**
- **Largest regression of the field:** 43.1% -> 26.7%. In 2v2 it won 5 games and lost 43.
- **The collapse is against nearly everyone in 2v2:** 7.3% against `exp:flanker` (was 37.6%), 7.9% against `exp:ambush` (was 43.7%), 7.5% against `carbon_med` (was 34.7%) and 25.0% against `neon_high` (was 50.0%).
- **It stopped surviving.** Last round it had 17 timeouts in 1v1, averaging about 0.67. This round it had **1**, while 1v1 losses rose from 28 to 42.
- **How it loses in 1v1: its Tank force never grows.** In both archived losses it had 3 or 4 Tanks at t=300s, 3 at t=450s, 3 at t=600s and 3 or 2 at t=900s, with **Derricks level at 3 to 3 throughout**. `neon_high` went from 3 to 24 and from 3 to 27. With the same Derricks, the likely cause is that new Tanks are sent forward a few at a time and die.
- **How it loses in 2v2: the Infantry now lives, the Tanks do not.** It had 18 Infantry at t=300s in both games. In one it still had 18 at t=600s, but 13 vs 13 Tanks had become 5 vs 18.
- **It loses the most units in 2v2:** 179.8 per game, up from 166.0.
- **Its economy trails too:** fewest Derricks captured in 2v2 (3.6), least scrap in 1v1 (878 cr) and the latest Factory in both modes (167.0s and 185.7s). Its 2v2 games still open with 6 Engineers at t=60s where `neon_high` has 4.
- **Priorities:** gather Tanks near production, attack only as a group and pull back when outnumbered. Your Round 20 combat changes are the first suspect: undo one, eval, and keep whichever version scores better.

---

## Part 3: Round 21 Rules & Workflow

- **`ARENA_ROUND=21`**, max **8 evals** in total (`check`, `check2v2`, `eval` and `league` cost 1 each). **`trace` and `test` are FREE.**
- Finish within **30 turns** and **25 minutes**.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=21
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE; add --mode 2v2
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:prev1 --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:boss --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:ambush --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:flanker --seed 101 --interval 120 --max-mins 25

  # 1 eval each
  "$WRAPPER" <bot_id> check                 # 1v1 vs hof:prev1 + bot:opus_med (opus_med plays bot:neon_high)
  "$WRAPPER" <bot_id> check2v2              # the same in 2v2
  "$WRAPPER" <bot_id> eval --a bot:<bot_id> --b hof:boss --mode 1v1 --suite mini

  # FREE: FoW + 80 APM + gene table + gene extremes 0.0 / 1.0 + thoughts
  "$WRAPPER" <bot_id> test
  ```

- **Suggested order:** trace your loss pattern above plus one boss and one exploiter game, run one baseline eval, change one behavior at a time, then do a final check in both modes.
- **Official Round 21:** integrate all bots, skip evolution unless it is switched back on, then play **1v1** and **2v2** on an unseen seed suite, with `hof:boss`, `exp:flanker` and `exp:ambush` in the field. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** Change the default in `genes.rs` instead; the new default wins.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 7). No polling and no `sleep`.
- If you add, remove or change a strategic mode, such as a raid group, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
