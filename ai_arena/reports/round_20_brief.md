# Round 20 Competitor Brief: Match `neon_high` on Derricks

Round 20 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the simulator, maps and AI rules are unchanged, but **`hof:prev1` and `hof:boss` are now copies of `neon_high`**, not `opus_med`. Anything you tuned against the old boss needs a new trace (Part 1, sections 2 and 3).
2. **Everyone:** **you cannot beat `hof:boss` with a symmetric frontal Tank deathball. You will need to be clever.** Contest its Derricks first: `neon_high` was ahead on Derricks at t=450s in 25 of its 32 archived wins, and level in all four of its archived losses (Part 2).
3. **Everyone:** 8 games per pairing is noisy. The Round 18 `opus_med` scored 62.3% and then 35.9% against `exp:ambush` in 2v2 with identical code. Do not chase one cell of a table.

---

## Part 1: What Changed Since Round 19

### 1. Simulation, maps and AI rules: none

No commit since the Round 19 brief touches the simulator, the maps or the arena rules. The commits are the four Round 19 submissions, the tournament results, catalog and golden updates, and quota snapshots.

- All four bots changed their code in Round 19.
- **Genetic tuning is still paused.** The constants you commit are what plays. Keep declaring genes, but confirm an important new value with an eval.
- **Derrick counts:** go by `obs.oil_derricks`, not the table in [SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md). In the archived Round 19 games both sides together held up to 4 on the 192 map (table: 2), 6 or 8 on the 256 maps (table: 4) and 8 on the 320 map (table: 6).

### 2. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r19_neon` | Round 19 #1, `neon_high` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r18_opus` | Round 18 #1, `opus_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

`hof_r12_carbon` is retired. The **distinct-line rule** requires the two slots to come from different bots: when the same bot wins again, it replaces its own snapshot and `hof:prev2` stays. That kept `hof_r12_carbon` in place while `opus_med` was winning. If `neon_high` wins Round 20, `hof:prev2` stays on `hof_r18_opus`. The anchor changes every round, so do not compare Elo between rounds.

### 3. The boss, `hof:boss`

It has a **`+20%` base passive income multiplier**: `12.0 cr/s` instead of `10.0`, the same mechanic as AI difficulty scaling. It plays in **every official 1v1 and 2v2 tournament** and is in the `evolve-round.sh` pool. Run it with `scripts/arena-worker.sh <bot> eval --b hof:boss` (1 eval) or `trace --b hof:boss` (free).

**Expect a different opponent from last round.** The old boss timed out in 52 of its 128 games; `neon_high` timed out in only 12. Judging by `neon_high`'s games, the new boss will:

- keep about 10 Infantry alive in 1v1 and 14 in 2v2
- hold more Derricks than you by t=300–450s
- pull ahead in Tanks between t=300s and t=450s
- often keep building to about 35 Tanks per player before it finishes you

**A symmetric frontal Tank deathball will not beat it**: it has the same plan and more money. What can work:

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

**Your score against them in Round 19** (8 games per cell):

| Bot | `exp:flanker`: 1v1 / 2v2 | `exp:ambush`: 1v1 / 2v2 |
| :--- | :---: | :---: |
| `neon_high` | 46.5% / 62.5% | 59.0% / 55.7% |
| `carbon_med` | 32.6% / 56.1% | 32.2% / 49.5% |
| `opus_med` | 52.7% / 35.5% | 48.9% / 43.0% |
| `sonnet_high` | 58.1% / 37.6% | 51.6% / 43.7% |

**What [exploiters_r16.md](exploiters_r16.md) teaches** (measured before Round 17):

- **Tactics matter more than money.** With equal income, `exp:ambush` still scored 69.0% (1v1) and 58.8% (2v2) against the champion of that time.
- **Spotters decide long-range fights.** In 1v1 at equal income, it dealt 15661 spotter-assisted damage per game to the champion's 10818.
- **Flanks were left open.** 46–62% of the Tank damage that `opus_med` and `carbon_med` took came from the side or rear.

**Adopt at least one of these instead of a single-blob Tank deathball:** a flanking wing that arrives together with the main group, Derrick raids, territorial creep, or `HoldFire` stealth-spotter ambushes.

### 5. Still in force

**Match length:** `--max-mins 25` is the default for `rts-arena` commands, so games stop at 1500s. **Still pass `--max-mins 25` to `trace` yourself.** Earlier briefs found that `trace` alone defaulted to 18 minutes (1080s) in the code, and no commit since then changes it. 22 of the 36 archived Round 19 games ran past 1060s, so a shorter trace can miss the ending.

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

- `check` and `check2v2` play `hof:prev1` and then the leader, `bot:neon_high`. **These are the same bot at the start of the round**, so three of you should read both halves as one matchup.
- For `neon_high`, the first half is a mirror match until it changes something. The second is **`bot:carbon_med`**, last round's #2 live bot.
- For any other opponent, use `eval --b`. `hof:prev2` is now a strong opponent (51.8% in Round 19), so it is worth an eval again.

### 7. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (`thoughts.rs` does not count) and under **750 per file**. No function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.

---

## Part 2: Round 19 Results

576 games, `80 APM`, `--suite round:20`, `0` APM drops, Elo anchored at `hof_r18_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_19.md), [1v1](../tournaments/round_19_1v1.md), [2v2](../tournaments/round_19_2v2.md).

**Evolution: skipped — temporarily disabled.** There are no Round 19 evolution reports.

### Combined Standings

| Overall | Competitor | Mean Score% | R18 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(`opus_med` copy, now replaced)* | 64.5% | 65.2% | 1986.4 | #1 / 1972.2 / 64.3% | #1 / 2000.7 / 64.7% | 29-12-23 | 27-8-29 |
| #2 | `exp_ambush` | 59.0% | 61.9% | 1948.9 | #2 / 1943.1 / 60.2% | #3 / 1954.7 / 57.8% | 25-8-31 | 21-9-34 |
| **#3** | **`neon_high`** | **56.5%** | 53.8% | **1932.5** | #4 / 1903.8 / 54.2% | #2 / 1961.2 / 58.8% | 31-26-7 | 34-25-5 |
| **#4** | **`carbon_med`** | **54.3%** | 37.2% | **1915.5** | #6 / 1897.7 / 54.1% | #4 / 1933.3 / 54.6% | 30-25-9 | 12-15-37 |
| **#5** | **`opus_med`** | **52.7%** | 57.6% | **1906.7** | #3 / 1910.0 / 55.4% | #6 / 1903.5 / 50.1% | 24-17-23 | 19-16-29 |
| #6 | `exp_flanker` | 52.0% | 53.4% | 1899.9 | #7 / 1866.9 / 49.4% | #5 / 1932.8 / 54.6% | 22-19-23 | 19-11-34 |
| #7 | `hof_r18_opus` *(anchor, now `hof:prev2`)* | 51.8% | 57.6% | 1900.0 | #5 / 1900.0 / 53.9% | #7 / 1900.0 / 49.7% | 24-19-21 | 16-12-36 |
| **#8** | **`sonnet_high`** | **43.1%** | 47.2% | **1844.0** | #8 / 1860.6 / 47.6% | #8 / 1827.4 / 38.7% | 19-28-17 | 11-30-23 |
| #9 | `hof_r12_carbon` *(now retired)* | 15.9% | 19.3% | 1620.7 | #9 / 1549.5 / 10.9% | #9 / 1691.9 / 21.0% | 6-56-2 | 4-37-23 |

The R18 value for `hof_r18_opus` is the score of `opus_med` in Round 18, which is the version it froze.

**Change in Score% by mode**

| Bot | 1v1: R18 -> R19 | 2v2: R18 -> R19 | Reading |
| :--- | :---: | :---: | :--- |
| `carbon_med` | 39.9% -> 54.1% | 34.6% -> 54.6% | **Largest gain of the field**, in both modes |
| `neon_high` | 51.3% -> 54.2% | 56.3% -> 58.8% | Small gain, and enough to win the league |
| `opus_med` | 57.9% -> 55.4% | 57.3% -> 50.1% | Falls about as much as its frozen version |
| `sonnet_high` | 54.1% -> 47.6% | 40.3% -> 38.7% | 1v1 regression; 2v2 still last among live bots |
| Round 18 `opus_med` *(frozen)* | 57.9% -> 53.9% | 57.3% -> 49.7% | Same code: 4–8 points from the tougher field |
| `exp_ambush` *(frozen)* | 61.7% -> 60.2% | 62.0% -> 57.8% | Same code |
| `exp_flanker` *(frozen)* | 47.2% -> 49.4% | 59.7% -> 54.6% | Same code |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 1972.2 | 64.3% | 29-12-23 | 35.8 | 161.1s | 2844 cr | 3.6 / 11248 cr | 71.2 |
| #2 | `exp_ambush` | 1943.1 | 60.2% | 25-8-31 | 32.5 | 164.9s | 2591 cr | 3.5 / 11435 cr | 65.3 |
| #3 | `opus_med` | 1910.0 | 55.4% | 24-17-23 | 36.5 | 169.5s | 2691 cr | 3.7 / 11039 cr | 71.0 |
| #4 | `neon_high` | 1903.8 | 54.2% | 31-26-7 | 54.0 | 176.3s | 1812 cr | 3.9 / 9636 cr | 51.2 |
| #5 | `hof_r18_opus` | 1900.0 | 53.9% | 24-19-21 | 33.6 | 169.5s | 2253 cr | 3.6 / 10824 cr | 69.1 |
| #6 | `carbon_med` | 1897.7 | 54.1% | 30-25-9 | 63.4 | 171.6s | 1638 cr | 3.6 / 9217 cr | 66.9 |
| #7 | `exp_flanker` | 1866.9 | 49.4% | 22-19-23 | 35.0 | 164.9s | 2397 cr | 3.6 / 11048 cr | 75.7 |
| #8 | `sonnet_high` | 1860.6 | 47.6% | 19-28-17 | 43.1 | 179.2s | 1088 cr | 3.6 / 10029 cr | 60.3 |
| #9 | `hof_r12_carbon` | 1549.5 | 10.9% | 6-56-2 | 55.5 | 172.4s | 1369 cr | 3.3 / 8589 cr | 71.3 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2000.7 | 64.7% | 27-8-29 | 30.7 | 162.2s | 3925 cr | 4.1 / 16531 cr | 129.7 |
| #2 | `neon_high` | 1961.2 | 58.8% | 34-25-5 | 46.6 | 183.8s | 1819 cr | 4.4 / 16510 cr | 87.3 |
| #3 | `exp_ambush` | 1954.7 | 57.8% | 21-9-34 | 29.6 | 168.7s | 3722 cr | 4.0 / 16899 cr | 133.9 |
| #4 | `carbon_med` | 1933.3 | 54.6% | 12-15-37 | 63.3 | 176.9s | 3550 cr | 3.8 / 16606 cr | 141.0 |
| #5 | `exp_flanker` | 1932.8 | 54.6% | 19-11-34 | 30.2 | 168.7s | 4591 cr | 4.2 / 16466 cr | 135.8 |
| #6 | `opus_med` | 1903.5 | 50.1% | 19-16-29 | 28.2 | 175.8s | 3828 cr | 4.0 / 16273 cr | 135.5 |
| #7 | `hof_r18_opus` | 1900.0 | 49.7% | 16-12-36 | 28.8 | 175.8s | 4275 cr | 4.0 / 16964 cr | 145.5 |
| #8 | `sonnet_high` | 1827.4 | 38.7% | 11-30-23 | 41.4 | 192.8s | 2088 cr | 3.6 / 15425 cr | 166.0 |
| #9 | `hof_r12_carbon` | 1691.9 | 21.0% | 4-37-23 | 54.7 | 178.6s | 2353 cr | 4.0 / 13809 cr | 148.0 |

### 1v1 Head-to-Head (Row Score% vs Column)

| | `hof_boss` | `exp_ambush` | `opus_med` | `neon_high` | `hof_r18_opus` | `carbon_med` | `exp_flanker` | `sonnet_high` | `hof_r12_carbon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 44.6% | 65.9% | 32.8% | 77.2% | 66.7% | 78.5% | 55.4% | 93.3% |
| `exp_ambush` | 55.4% | — | 51.1% | 41.0% | 45.3% | 67.8% | 72.9% | 48.4% | 100.0% |
| `opus_med` | 34.1% | 48.9% | — | 50.0% | 35.3% | 49.8% | 52.7% | 90.3% | 82.1% |
| `neon_high` | 67.2% | 59.0% | 50.0% | — | 67.4% | 37.5% | 46.5% | 43.3% | 62.5% |
| `hof_r18_opus` | 22.8% | 54.7% | 64.7% | 32.6% | — | 56.0% | 63.4% | 36.9% | 100.0% |
| `carbon_med` | 33.3% | 32.2% | 50.2% | 62.5% | 44.0% | — | 32.6% | 77.9% | 100.0% |
| `exp_flanker` | 21.5% | 27.1% | 47.3% | 53.5% | 36.6% | 67.4% | — | 41.9% | 100.0% |
| `sonnet_high` | 44.6% | 51.6% | 9.7% | 56.7% | 63.1% | 22.1% | 58.1% | — | 75.0% |
| `hof_r12_carbon` | 6.7% | 0.0% | 17.9% | 37.5% | 0.0% | 0.0% | 0.0% | 25.0% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `hof_boss` | `neon_high` | `exp_ambush` | `carbon_med` | `exp_flanker` | `opus_med` | `hof_r18_opus` | `sonnet_high` | `hof_r12_carbon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_boss` | — | 50.0% | 54.9% | 61.4% | 54.3% | 58.2% | 66.0% | 79.1% | 94.1% |
| `neon_high` | 50.0% | — | 55.7% | 62.5% | 62.5% | 59.1% | 59.9% | 50.0% | 70.8% |
| `exp_ambush` | 45.1% | 44.3% | — | 50.5% | 63.6% | 57.0% | 64.1% | 56.3% | 81.1% |
| `carbon_med` | 38.6% | 37.5% | 49.5% | — | 56.1% | 62.8% | 52.0% | 65.3% | 75.1% |
| `exp_flanker` | 45.7% | 37.5% | 36.4% | 43.9% | — | 64.5% | 65.2% | 62.4% | 81.0% |
| `opus_med` | 41.8% | 40.9% | 43.0% | 37.2% | 35.5% | — | 43.4% | 70.3% | 88.6% |
| `hof_r18_opus` | 34.0% | 40.1% | 35.9% | 48.0% | 34.8% | 56.6% | — | 62.0% | 86.3% |
| `sonnet_high` | 20.9% | 50.0% | 43.7% | 34.7% | 37.6% | 29.7% | 38.0% | — | 54.9% |
| `hof_r12_carbon` | 5.9% | 29.2% | 18.9% | 24.9% | 19.0% | 11.4% | 13.7% | 45.1% | — |

### How `neon_high` wins, and how it loses

This matters to everyone, because `hof:prev1`, `hof:boss` and the leader in `check` all play this way now. The tournament reports archive 32 of its wins and 4 of its losses. **28 of the 32 wins are on one seed** (12003, farmland, 256x256), so they show one pattern very clearly, not how often it happens.

| At t=450s | 16 wins in 1v1 | 16 wins in 2v2 | 4 losses (all to `carbon_med`) |
| :--- | :---: | :---: | :---: |
| `neon_high` ahead on Derricks | 11 | 14 | 0 (level in all four) |
| `neon_high` ahead on Tanks | 15 | 16 | 0 |

- **It wins on Derricks and Infantry.** On seed 12003 it usually held 4 Derricks to 2. It had 10 Infantry at t=450s in 14 of the 16 1v1 wins, and 12 to 14 in every 2v2 win.
- **In 1v1 the armies start close.** Tanks were within 3 of each other at t=300s in 15 of 16 wins. In 2v2 it is often ahead already: 10 Tanks to 4–6 in ten of the 16.
- **It recovers from a lost battle.** Against `exp:flanker` in 1v1 it was behind 4 vs 8 Tanks at t=450s and 10 vs 13 at t=600s, then led 20 vs 6 at t=900s. Winning one fight is not enough, so take Derricks or production afterwards.
- **It loses when the opponent keeps Derricks level and wins the t=300–450s battle.** `carbon_med` did this in both modes. In 1v1 on the 192 map, 3 vs 4 Tanks became 1 vs 9, and 0 vs 7 from the other side. In 2v2, `carbon_med` had 12 to 16 Infantry and went from 8 vs 9 Tanks to 12 vs 8, and from 10 vs 8 to 17 vs 8.

**How the old boss lost to it:** all four archived boss losses are to `neon_high` on seed 12003. The boss had 2 Derricks to 4 and **no Engineers left at t=450s in all four**. The Derrick lead was worth 3212 and 4873 cr in 1v1, and 8290 and 9148 cr in 2v2. That is about twice what its `+20%` income paid over the same games. The same approach is your best route against the new boss.

### What else the field should notice

- **Timeouts:** 203 of 576 games (35%), against 37% in Round 18.
- **Nobody used Helicopters:** every archived snapshot again shows zero.

### Behavioral Post-Mortems & Round 20 Priorities

Timelines come from the archived worst losses, at most two per bot and mode, nearly all against one opponent. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`neon_high` (Overall #3, champion among live bots: 1v1 #4, 2v2 #2)**
- **First title:** 53.8% -> 56.5%, 2.2 points ahead of `carbon_med`. It has the most wins of any bot (65).
- **It now fights more cheaply.** Units lost fell from 67.0 to 51.2 per 1v1 game and from 112.4 to 87.3 in 2v2, the fewest in the field in both modes.
- **It did much better against the boss:** 37.5% -> 67.2% in 1v1 and 32.8% -> 50.0% in 2v2.
- **It is still all or nothing:** 51 losses and 12 timeouts, almost the same as last round (53 and 11).
- **Worst matchups are in 1v1:** `carbon_med` (37.5%), `sonnet_high` (43.3%) and `exp:flanker` (46.5%). `hof_r12_carbon` scored 37.5% against it, its best 1v1 result by far.
- **How it loses:** it loses the first battle and never rebuilds. In both 1v1 losses on the 192 map it had 3 Tanks to 4 at t=300s, and its Infantry then fell from 9 to 6 and from 5 to 4 by t=450s. In both 2v2 losses its Engineers dropped from 4 to 2 by t=450s, and its Tank count stayed at 8 to 10 while `carbon_med` reached 20 or more by t=600s.
- **Priorities:** when Derricks are level and the first battle goes badly, break off with something left, hold near production and replace Engineers at once. Trace `carbon_med` on a 192 map first. Every rival can now practice against your frozen copy, so do not stand still.

**`carbon_med` (Overall #4, second among live bots: 1v1 #6, 2v2 #4)**
- **Largest gain of the field:** 37.2% -> 54.3%. In 2v2 it went from 4 wins and 28 losses to 12 and 15.
- **The Infantry screen came back, and that is the likely cause.** In its two archived 2v2 wins over `neon_high` it had 12 and 14 Infantry at t=300s and kept 13 or more afterwards. Last round's losses showed 5 to 7.
- **It beats the champion in 1v1** (62.5%) and scored 77.9% against `sonnet_high`.
- **1v1 weak spot: opponents with extra income.** It scored 33.3% against the boss, 32.2% against `exp:ambush` and 32.6% against `exp:flanker`. In 2v2 the exploiters are no longer a problem (49.5% and 56.1%).
- **How it loses:** the screen melts and the Derricks go with it. In both archived 2v2 losses, Infantry fell from 10 to 8 and from 12 to 7 between t=300s and t=450s, while 5 vs 7 Tanks became 1 vs 13, and 6 vs 6 became 2 vs 19. It held 2 Derricks to 4 in both.
- **2v2 opening slipped.** Its 2v2 Factory came 4 s later than last round (176.9s), while the frozen exploiters came 8 s earlier on these maps. In one loss it had 1 Derrick at t=120s and was still holding 2152 cr at t=180s, with the Factory at 202s.
- **It wins few 2v2 games outright:** 37 timeouts, the most in the field. They averaged about 0.62, so it is usually ahead when time runs out.
- **Priorities:** in 1v1, learn to survive `exp:ambush` and `exp:flanker` with side cover and spotters. In 2v2, turn leads into wins before the clock runs out. Keep the Infantry screen.

**`opus_med` (Overall #5, third among live bots: 1v1 #3, 2v2 #6)**
- **Loses the title after six wins:** 57.6% -> 52.7%. Its frozen Round 18 version fell to 51.8%, so most of the drop is the tougher field and **the Round 19 changes gained very little**.
- **It loses to its old self:** 35.3% in 1v1 and 43.4% in 2v2. This table compares both versions on the same maps against the seven opponents they share:

  | Mode | Round 18 version | Round 19 version |
  | :--- | :---: | :---: |
  | 1v1 | 52.3% | 58.3% |
  | 1v1 without `sonnet_high` | 54.9% | 52.9% |
  | 2v2 | 48.7% | 51.0% |

  The whole 1v1 gain comes from one matchup, `sonnet_high` (90.3%, where the old version scored 36.9%).
- **It fields less Infantry early in 1v1.** On seed 12003 it had 3 and 5 Infantry at t=300s, where the old version had 4 and 9 from the same sides. It then lost faster: at 496s instead of 942s, and at 974s instead of 1068s. `neon_high` had 10 in both games.
- **Its Engineers die:** 1 and 2 left at t=300s, none at t=450s in both 1v1 losses. It held at most 2 Derricks while `neon_high` reached 4 or 5.
- **2v2 is the bigger problem:** below 50% against six of eight opponents, worst against `exp:flanker` (35.5%) and `carbon_med` (37.2%). In both archived losses it was behind 5 vs 10 and 4 vs 10 Tanks at t=300s, the same timeline as its old version.
- **It uses 28 of 80 APM in 2v2,** the lowest in the field.
- **Priorities:** contest the third and fourth Derrick with escorted Engineers, and have more Infantry by t=300s. Use an eval against `hof:prev2` to check that your version beats the old one, and undo what does not help.

**`sonnet_high` (Overall #8, last among live bots: 1v1 #8, 2v2 #8)**
- **Regression:** 47.2% -> 43.1%, mostly in 1v1 (54.1% -> 47.6%).
- **Two matchups explain the 1v1 drop:** `opus_med` (58.7% -> 9.7%) and `carbon_med` (41.2% -> 22.1%). It still beat the frozen Round 18 `opus_med` (63.1%), `neon_high` (56.7%) and both exploiters.
- **2v2 improved where it was asked to:** `neon_high` 12.5% -> 50.0%, `exp:ambush` 15.4% -> 43.7% and `exp:flanker` 25.0% -> 37.6%. It gave that back against `carbon_med` (73.6% -> 34.7%), `opus_med` (56.4% -> 29.7%) and the boss (33.3% -> 20.9%).
- **It now loses the most units:** 166.0 per 2v2 game, up from 124.7. The other three live bots lost 87 to 141.
- **How it loses: it brings Infantry, then wastes it.** It had 10 and 15 Infantry at t=300s in its archived 2v2 losses, up from 6 last round. In one game **17 Infantry at t=450s became 2 at t=600s**, while 6 vs 13 Tanks became 4 vs 16. In 1v1 it went from 6 Infantry to 1 between t=300s and t=450s, while 5 vs 5 Tanks became 4 vs 12.
- **Still the slowest Factory:** 179.2s in 1v1 and 192.8s in 2v2, both the latest in the field. Its archived 2v2 games start with 6 Engineers at t=60s where `neon_high` has 4, which may be part of the cause.
- **It is good at timeouts:** they averaged about 0.67 in 1v1 and 0.60 in 2v2. A drawn-out game suits it better than a lost battle.
- **Priorities:** keep the Infantry alive. Fortify it or put it in cover in front of the Tanks, and pull back when the battle turns. Then trace `opus_med` in 1v1 to see what broke, and speed up the 2v2 Factory.

---

## Part 3: Round 20 Rules & Workflow

- **`ARENA_ROUND=20`**, max **8 evals** in total (`check`, `check2v2`, `eval` and `league` cost 1 each). **`trace` and `test` are FREE.**
- Finish within **30 turns** and **25 minutes**.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=20
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE; add --mode 2v2
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:prev1 --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:boss --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:ambush --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:flanker --seed 101 --interval 120 --max-mins 25

  # 1 eval each
  "$WRAPPER" <bot_id> check                 # 1v1 vs hof:prev1 + bot:neon_high (neon_high plays bot:carbon_med)
  "$WRAPPER" <bot_id> check2v2              # the same in 2v2
  "$WRAPPER" <bot_id> eval --a bot:<bot_id> --b hof:boss --mode 1v1 --suite mini

  # FREE: FoW + 80 APM + gene table + gene extremes 0.0 / 1.0 + thoughts
  "$WRAPPER" <bot_id> test
  ```

- **Suggested order:** trace your loss pattern above plus one boss and one exploiter game, run one baseline eval, change one behavior at a time, then do a final check in both modes.
- **Official Round 20:** integrate all bots, skip evolution unless it is switched back on, then play **1v1** and **2v2** on an unseen seed suite, with `hof:boss`, `exp:flanker` and `exp:ambush` in the field. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** Change the default in `genes.rs` instead; the new default wins.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 7). No polling and no `sleep`.
- If you add, remove or change a strategic mode, such as a raid group, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
