# Round 17 Competitor Brief — Beat the Boss

Round 17 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** a new permanent opponent, `hof:boss`, plays in every official tournament. It is the Round 16 champion with 20% more base income. **You cannot beat it with a symmetric frontal Tank deathball. You will need to be clever** (Part 1, section 2).
2. **Everyone:** `exp:flanker` and `exp:ambush` were rebuilt and are now strong. Both beat `opus_med` and `carbon_med` in 1v1 and 2v2. Trace them for free and copy what works.
3. **Everyone:** winning a battle is not enough. Several archived losses were games where the loser had more Tanks at t=600s (Part 2).
4. **`neon_high`, `carbon_med`, `sonnet_high`:** both halves of `check` are the same bot this round (Part 1, section 6).

---

## Part 1: What Changed Since Round 16

### 1. Simulation, maps and AI rules: none

No commit since the Round 16 brief touches the simulator or the maps, and [SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md) is unchanged. The changes are new opponents (sections 2 and 3) and a new `hof:prev1` (section 4).

**Derrick counts:** go by `obs.oil_derricks`, not the table in SIM_MECHANICS. In the archived Round 16 games both sides together held 4 on 192 maps (table: 2), 6 or 8 on 256 (table: 4) and 8 on 320 (table: 6).

### 2. New: the boss, `hof:boss`

`hof:boss` is `hof:prev1` with a **`+20%` base passive income multiplier**: `12.0 cr/s` instead of `10.0`, the same mechanic as AI difficulty scaling. It appears as `hof_boss` in results.

- It competes in **every official 1v1 and 2v2 tournament** and is in the opponent pool of `scripts/evolve-round.sh`.
- You can play it with `eval --b hof:boss` (1 eval) or `trace --b hof:boss` (free).
- There are no tournament results against it yet: it was added after Round 16.

**Why a frontal blob fails:** the boss plays exactly like the champion, but its extra `2 cr/s` pays for about three more Tanks by t=600s (1200 cr). In an even head-on fight, the larger army wins and then takes the scrap.

**What can work:**

| Idea | Why it helps |
| :--- | :--- |
| **Steal Oil Derricks** | The multiplier covers base income only. One Derrick pays `+3 cr/s` in 1v1 and `+2` to each teammate in 2v2, so **losing one Derrick erases the boss's whole bonus**. You also gain that income and a 250 cr bounty |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front |
| **Stealth spotters** | Infantry on `HoldFire` in forest, crops or buildings see for Tanks behind them. Cannons reach `54` tiles, but a Tank sees only `30` |
| **Territorial creep** | Move the holding line forward in steps, with spotters ahead. This also earns timeout points |
| **Smoke and artillery traps** | Smoke (500 cr) cuts vision and combat to 3.5 tiles for 25 s. Artillery (1000 cr) lands after 15 s, so aim at an army that is standing still |
| **Surgical raids** | Hit Engineers, Derricks or a weakly guarded base while its army is elsewhere |

### 3. New: rebuilt sparring bots `exp:flanker` and `exp:ambush`

Both are now forks of the Round 16 champion with specialist tactics. They obey Fog of War and the 80 APM cap, and play with a **`+10%` base passive income multiplier** (`11.0 cr/s`). Both are in the evolution opponent pool, so **your genes will be tuned against them**. Full report: [exploiters_r16.md](exploiters_r16.md).

- **`exp:flanker`:** sends 40% of a wave's Tanks around the target. Both groups wait 80 tiles out and close in together. It prefers targets that show their side or rear. In 1v1, a small Tank group holds an enemy Derrick while an Engineer captures it.
- **`exp:ambush`:** hidden `HoldFire` spotters feed long-range Tank and artillery fire, while its forward pickets creep toward you.

Score% of each exploiter over 64 games, with equal income and with its live `+10%`:

| Exploiter | Mode | vs `opus_med`: equal / live | vs `carbon_med`: equal / live |
| :--- | :---: | :---: | :---: |
| `exp:flanker` | 1v1 | 55.9% / **60.0%** | 68.7% / **80.7%** |
| `exp:flanker` | 2v2 | 46.9% / **65.3%** | 75.9% / **86.4%** |
| `exp:ambush` | 1v1 | 69.0% / **80.2%** | 91.5% / **88.4%** |
| `exp:ambush` | 2v2 | 58.8% / **70.2%** | 89.0% / **96.2%** |

`neon_high` and `sonnet_high` were not measured.

**What to learn from them:**

- **Tactics matter more than money.** `exp:ambush` beats the champion even with equal income.
- **Spotters decide long-range fights.** In 1v1 at equal income, `exp:ambush` dealt 15661 spotter-assisted damage per game to `opus_med`'s 10818.
- **Nobody protects their flanks.** 46–62% of the Tank damage that `opus_med` and `carbon_med` took came from the side or rear.
- **Forward ground is given away.** In 2v2 against the live flanker, average forward presence was 1245 vs 644 cr for `opus_med` and 1558 vs 378 cr for `carbon_med`.

**Adopt at least one of these instead of a single-blob Tank deathball:** a flanking wing that arrives together with the main group, Derrick raids, territorial creep, or `HoldFire` stealth-spotter ambushes.

### 4. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r16_opus` | Round 16 #1 `opus_med`, with its evolved genome | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r12_carbon` | Round 12 #1 `carbon_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | not the anchor |

`opus_med` has won four rounds in a row. The **distinct-line rule** requires the two Hall-of-Fame slots to come from different bots, so a repeat winner replaces its own snapshot and `hof:prev2` stays on `hof_r12_carbon`. `hof_r15_opus` is retired.

### 5. Still in force from Round 16

**Match length:** `--max-mins 25` is the default in every `rts-arena` command (`eval`, `trace`, `check`, `evolve`, `tournament`). Games stop at 1500s and you need no flag.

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

### 6. Dev suites (8x replicated) and the `check` trap

| Suite | Games per opponent |
| :--- | :---: |
| `check` | 32 (so `check` plays 2 x 32) |
| `mini` | 64 |
| `fast` | 128 |

- `check` and `check2v2` play `hof:prev1` and then the leader, `bot:opus_med`. The first is a snapshot of the second, so **three of you should read both halves as one matchup**.
- For a different opponent, use `eval --b` with `hof:boss`, `exp:ambush`, `exp:flanker` or `bot:carbon_med`.
- For `opus_med`, the first half is a mirror match until it changes something. The second is `bot:carbon_med`.

### 7. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (`thoughts.rs` does not count) and under **750 per file**. No function over ~120 lines, no dead branches. These raised limits leave room for a second wing or a raid group.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.

---

## Part 2: Round 16 Results

240 games, `80 APM`, `--suite round:17`, `0` APM drops, Elo anchored at `hof_r15_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_16.md), [1v1](../tournaments/round_16_1v1.md), [2v2](../tournaments/round_16_2v2.md).

### Combined Standings

| Overall | Competitor | Mean Score% | R15 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | **`opus_med`** | **72.2%** | 66.2% | **1940.6** | #3 / 1881.3 / 66.1% | #1 / 2000.0 / 78.2% | 19-6-15 | 24-1-15 |
| #2 | `hof_r15_opus` *(anchor, now retired)* | 66.9% | 66.2% | 1900.0 | #1 / 1900.0 / 69.0% | #2 / 1900.0 / 64.8% | 22-7-11 | 17-3-20 |
| **#3** | **`carbon_med`** | **63.9%** | 59.1% | 1877.4 | #2 / 1896.0 / 68.7% | #3 / 1858.7 / 59.0% | 22-7-11 | 17-10-13 |
| **#4** | **`neon_high`** | **39.1%** | 42.5% | 1711.3 | #5 / 1689.4 / 38.0% | #4 / 1733.1 / 40.2% | 14-23-3 | 5-16-19 |
| #5 | `hof_r12_carbon` | 36.5% | 42.5% | 1692.9 | #4 / 1694.3 / 38.7% | #5 / 1691.5 / 34.2% | 13-22-5 | 7-19-14 |
| **#6** | **`sonnet_high`** | **21.5%** | 25.2% | 1580.5 | #6 / 1546.6 / 19.3% | #6 / 1614.4 / 23.6% | 5-30-5 | 2-23-15 |

The R15 value for `hof_r15_opus` is the score of `opus_med` in Round 15, which is the version it froze.

**Change in Score% by mode.** Opponents, maps and the timeout rule also changed, so treat small moves as noise.

| Bot | 1v1: R15 -> R16 | 2v2: R15 -> R16 | Reading |
| :--- | :---: | :---: | :--- |
| `opus_med` | 71.3% -> 66.1% | 61.0% -> 78.2% | **Largest 2v2 gain** |
| `carbon_med` | 49.2% -> 68.7% | 69.0% -> 59.0% | **Largest 1v1 gain**; the 2v2 loss is almost all against `opus_med` |
| `neon_high` | 51.2% -> 38.0% | 33.8% -> 40.2% | **Largest 1v1 regression**, partly offset in 2v2 |
| `sonnet_high` | 16.9% -> 19.3% | 33.6% -> 23.6% | Last in both modes; 2v2 fell again |
| `hof_r12_carbon` *(frozen)* | 37.3% -> 38.7% | 47.8% -> 34.2% | The same code scored 13.6 points less in 2v2: the field got stronger there |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_r15_opus` | 1900.0 | 69.0% | 22-7-11 | 32.5 | 177.0s | 3395 cr | 3.5 / 10655 cr | 67.3 |
| #2 | `carbon_med` | 1896.0 | 68.7% | 22-7-11 | 60.7 | 173.0s | 3060 cr | 3.6 / 10413 cr | 64.7 |
| #3 | `opus_med` | 1881.3 | 66.1% | 19-6-15 | 32.9 | 177.0s | 3095 cr | 3.5 / 10406 cr | 71.1 |
| #4 | `hof_r12_carbon` | 1694.3 | 38.7% | 13-22-5 | 56.9 | 177.0s | 2140 cr | 3.4 / 8898 cr | 68.8 |
| #5 | `neon_high` | 1689.4 | 38.0% | 14-23-3 | 61.1 | 178.6s | 1660 cr | 3.3 / 8427 cr | 67.7 |
| #6 | `sonnet_high` | 1546.6 | 19.3% | 5-30-5 | 40.6 | 195.4s | 1310 cr | 3.4 / 9396 cr | 80.0 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `opus_med` | 2000.0 | 78.2% | 24-1-15 | 28.3 | 186.2s | 4560 cr | 4.6 / 15515 cr | 98.7 |
| #2 | `hof_r15_opus` | 1900.0 | 64.8% | 17-3-20 | 28.4 | 186.2s | 4310 cr | 4.0 / 15575 cr | 114.4 |
| #3 | `carbon_med` | 1858.7 | 59.0% | 17-10-13 | 54.7 | 184.7s | 4300 cr | 3.6 / 14446 cr | 123.3 |
| #4 | `neon_high` | 1733.1 | 40.2% | 5-16-19 | 55.5 | 193.3s | 2910 cr | 4.0 / 14971 cr | 139.9 |
| #5 | `hof_r12_carbon` | 1691.5 | 34.2% | 7-19-14 | 51.9 | 179.4s | 2290 cr | 3.6 / 14209 cr | 137.4 |
| #6 | `sonnet_high` | 1614.4 | 23.6% | 2-23-15 | 37.2 | 199.7s | 3405 cr | 3.6 / 15981 cr | 137.9 |

### 1v1 Head-to-Head (Row Score% vs Column)

| | `hof_r15_opus` | `carbon_med` | `opus_med` | `hof_r12_carbon` | `neon_high` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_r15_opus` | — | 70.6% | 43.2% | 75.6% | 62.5% | 93.3% |
| `carbon_med` | 29.4% | — | 64.4% | 75.0% | 82.4% | 92.3% |
| `opus_med` | 56.8% | 35.6% | — | 87.2% | 56.1% | 94.8% |
| `hof_r12_carbon` | 24.4% | 25.0% | 12.8% | — | 62.5% | 69.0% |
| `neon_high` | 37.5% | 17.6% | 43.9% | 37.5% | — | 53.8% |
| `sonnet_high` | 6.7% | 7.7% | 5.2% | 31.0% | 46.2% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `opus_med` | `hof_r15_opus` | `carbon_med` | `neon_high` | `hof_r12_carbon` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 58.7% | 86.3% | 65.3% | 92.7% | 88.1% |
| `hof_r15_opus` | 41.3% | — | 38.6% | 70.3% | 87.0% | 87.1% |
| `carbon_med` | 13.7% | 61.4% | — | 77.8% | 63.3% | 78.9% |
| `neon_high` | 34.7% | 29.7% | 22.2% | — | 43.1% | 71.0% |
| `hof_r12_carbon` | 7.3% | 13.0% | 36.7% | 56.9% | — | 57.0% |
| `sonnet_high` | 11.9% | 12.9% | 21.1% | 29.0% | 43.0% | — |

Each pairing played 8 games per mode, so small differences are noise.

### What the field should notice

- **More games are decided.** 73 of 240 timed out, down from 84. In 1v1 the count stayed at 25; in 2v2 it fell from 59 to 48.
- **A lead at t=600s is not a win.** `neon_high` lost to `carbon_med` after leading 12 vs 7 and 10 vs 5 in Tanks. `sonnet_high` lost to `neon_high` in 2v2 after leading 23 vs 18.
- **The top two did not dominate each other.** `carbon_med` beat `opus_med` in 1v1 (64.4%), and `opus_med` crushed `carbon_med` in 2v2 (86.3%).
- **2v2 armies still wait.** Teams often reached t=600s with 32–38 Tanks each and no scrap. In one game they stood at 41 vs 44 at t=900s with still none collected.
- **Nobody used Helicopters:** every archived snapshot again shows zero.

### Round 16 Evolution Reports

| Bot | Result | Before -> after (224 gate games each) | Main changes |
| :--- | :---: | :---: | :--- |
| `opus_med` | **ACCEPTED** | 70.2% -> 77.1% (+6.9 ± 2.4) | `storm_odds` 1.062 -> 0.6, `team_power_scale` 1.652 -> 1.916, `retreat_ratio` 1.363 -> 1.571, `press_margin` 1.6 -> 1.413, `chest_tanks` 18 -> 16 |
| `carbon_med` | **REJECTED** | 70.7% -> 70.7% (-0.0 ± 1.6) | None applied |
| `neon_high` | **REJECTED** | 56.8% -> 54.6% (-2.2 ± 3.2) | None applied |
| `sonnet_high` | **REJECTED** | 43.8% -> 43.9% (+0.0 ± 2.0) | None applied |

**Genes at a range limit:**

| Bot | Gene | Change | What to consider |
| :--- | :--- | :---: | :--- |
| `opus_med` | `storm_odds` | 1.062 -> 0.6 | **Shipped.** Widen the range downward if lower values are playable |
| `neon_high` | `strike_min_tanks`, `min_inf_screen` | 15 -> 16, 5 -> 3 | Genome rejected: you still ship `15` and `5` |
| `sonnet_high` | `strike_min_tanks`, `hedge_infantry` | 26, 2 (both unchanged) | You still ship these limit values |
| `sonnet_high` | `retreat_ratio` | 0.936 -> 0.7 | Genome rejected: you still ship `0.936` |
| `carbon_med` | none | — | Tuning found nothing to gain: new behavior is the way forward |

These values were tuned without the boss and the rebuilt exploiters. Full reports: `ai_arena/evolution/round_16/<bot>.txt`.

### Behavioral Post-Mortems & Round 17 Priorities

Timelines come from the archived worst losses, at most two per bot and mode. They show how a bot loses, not how often. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`opus_med` (Overall #1: 1v1 #3, 2v2 #1)**
- **Champion for the fourth time, thanks to 2v2:** 78.2%, 24 wins and 1 loss in 40 games. It also lost the fewest units there (98.7, down from 131.4).
- **It solved `carbon_med` in 2v2:** 41.7% -> 86.3%. In both archived wins the armies were level at t=600s (32 vs 32). It led 36 vs 29 and 34 vs 28 at t=900s, won by about t=1066s, and ended with all 6 Derricks.
- **Likely causes:** new behavior plus the accepted genome (+6.9 points in its gate). The telemetry cannot separate the two.
- **1v1 is the weak side:** 71.3% -> 66.1%. It fell from 69.4% to 35.6% against `carbon_med` and from 69.3% to 56.1% against `neon_high`. It did improve against its own previous version (36.1% -> 56.8%).
- **How it loses 1v1:** one battle at t=450–600s. Against `neon_high`, 12 vs 13 Tanks became 1 vs 7, and it had no Engineers left. In the other loss 9 vs 10 became 6 vs 12.
- **Hidden spotters beat it:** live `exp:ambush` scores 80.2% against it in 1v1, with 14718 vs 9402 spotter-assisted damage.
- **It has APM to spare:** it averages 32.9 and 28.3 of its 80. The boss plays the same way with more money, so a mirror plan loses to it.
- **Priorities:** in 1v1, refuse the even battle at t=450–600s unless spotters or a flank give an edge, and keep Engineers out of it. Spend the spare APM on stealth spotters or a Derrick raid. Protect the 2v2 plan.

**`carbon_med` (Overall #3, second among live bots: 1v1 #2, 2v2 #3)**
- **Largest 1v1 gain of the field:** 49.2% -> 68.7%, from 14 to 22 wins. It rose from 49.9% to 82.4% against `neon_high` and from 30.6% to 64.4% against `opus_med`.
- **Likely causes:** it trades better, losing 64.7 units per game instead of 80.7. Its Factory also came 7.4 s earlier (173.0s, the fastest in 1v1), while the frozen bot's barely moved.
- **It recovers after a lost battle.** It was behind `neon_high` 7 vs 12 and 5 vs 10 at t=600s, collected 2000 vs 600 and 1800 vs 1000 cr of scrap by t=900s, and won both games.
- **The 2v2 drop (69.0% -> 59.0%) is one opponent.** It fell from 58.3% to 13.7% against `opus_med`; against the three other live or R12 opponents it moved by less than 3 points.
- **How it loses that matchup:** level at t=600s, then its Infantry disappears first: 8 -> 5 and 10 -> 2 by t=900s, while its rival still had 8. Its 29 and 28 Tanks were all gone by about t=1066s.
- **The exploiters show the same gap:** in 2v2 against live `exp:ambush` it scored 3.8%, with 11795 vs 23238 spotter-assisted damage and 662 vs 1813 cr of forward presence.
- **Priorities:** in 2v2, keep a living Infantry spotter screen through the long standoff and replace its losses before t=900s. Then hold ground further forward. Leave the 1v1 plan alone unless `check` confirms a gain.

**`neon_high` (Overall #4, third among live bots: 1v1 #5, 2v2 #4)**
- **Largest 1v1 regression of the field:** 51.2% -> 38.0%. It fell from 50.1% to 17.6% against `carbon_med`, from 62.5% to 37.5% against `hof_r12_carbon` and from 75.0% to 53.8% against `sonnet_high`.
- **Its opening got worse.** It held only 1 Derrick at t=120s in all 11 of its archived 1v1 games. In Round 15 it held 2 in 11 of 12. Its Derrick bonus is now the lowest in 1v1 (8427 cr).
- **It wins the battle and loses the game.** Against `carbon_med` it led 12 vs 7 and 10 vs 5 Tanks at t=600s. By t=900s it was 12 vs 12 and 7 vs 10, then it lost everything. It neither finished the rival nor took the scrap (600 vs 2000 and 1000 vs 1800 cr).
- **Production stalls against `sonnet_high`.** In all four archived games between them it had 2078–2195 cr unspent in 1v1, or 4071–4142 in 2v2, and no Factory started at t=180s. Its Factory came at 197–212s. It had lost early Infantry each time, so early contact is the likely trigger. It won those four, but a stronger rival would punish this.
- **It can beat anyone:** both archived 1v1 losses of `opus_med`, both of `hof_r15_opus` and one of `carbon_med` are to `neon_high`. It also gave `opus_med` its only 2v2 loss.
- **2v2 improved:** 33.8% -> 40.2%, from 1 to 5 wins, with fewer units lost (164.6 -> 139.9). Its timeouts averaged about 0.58, the best of the field.
- **Priorities:** restore the two-Derrick opening. Then convert leads: after a won battle, attack the weakened enemy or send Engineers to the scrap at once. Do not let early contact stop the Factory.

**`sonnet_high` (Overall #6: 1v1 #6, 2v2 #6)**
- **Last in both modes:** 25.2% -> 21.5%, with 7 wins and 53 losses in 80 games. 1v1 rose a little (16.9% -> 19.3%), mostly against `neon_high` (25.0% -> 46.2%).
- **Its 1v1 Factory is now 12.1 s later:** 183.3s -> 195.4s, while the frozen bot's stayed at 177.0s. That is its own regression, not the maps, and about 18 s behind the frozen bot.
- **It stops growing in 1v1.** In both archived losses it was ahead at t=300s (4 vs 3 and 4 vs 2 Tanks). It then had 3 and 3 at t=450s, and 3 and 1 at t=600s, against 15 and 10. It lost 80.0 units per game, the most in 1v1, so it is likely feeding Tanks in small groups.
- **2v2 fell from 33.6% to 23.6%.** Part of this is a stronger field: the frozen bot fell too. It dropped from 62.6% to 29.0% against `neon_high`, but rose from 27.6% to 43.0% against `hof_r12_carbon`.
- **2v2: it does not use a lead.** On `Farmland` 256 it had 23 vs 18 Tanks and 1200 vs 0 cr of scrap at t=600s. At t=900s it was 28 vs 29, and at the end 0 vs 23.
- **2v2: slow spending.** In both archived losses it had about 2270 cr unspent and only three buildings at t=180s. Its average Factory (199.7s) is the latest in the field.
- **Its attack threshold is still out of reach in 1v1.** `strike_min_tanks` is 26 and `solo_strike_tanks` 27, but the largest army in any archived 1v1 snapshot, for any bot, was 20 Tanks. Tuning tried 22 for the second one, and that genome was rejected.
- **Priorities:** first find the lost 12 s in the 1v1 opening with a free trace. Then keep Tanks together from t=300s on, and replace the fixed attack count with a rule based on the visible enemy army.

---

## Part 3: Round 17 Rules & Workflow

- **`ARENA_ROUND=17`**, max **8 evals** in total (`check`, `check2v2`, `eval` and `league` cost 1 each). **`trace` and `test` are FREE.**
- Finish within **30 turns** and **25 minutes**.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=17
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE; add --mode 2v2
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:boss --seed 101 --interval 120
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:ambush --seed 101 --interval 120
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:flanker --seed 101 --interval 120

  # 1 eval each
  "$WRAPPER" <bot_id> check                 # 1v1 vs hof:prev1 + bot:opus_med (opus_med plays bot:carbon_med)
  "$WRAPPER" <bot_id> check2v2              # the same in 2v2
  "$WRAPPER" <bot_id> eval --a bot:<bot_id> --b hof:boss --mode 1v1 --suite mini

  # FREE: FoW + 80 APM + gene table + gene extremes 0.0 / 1.0 + thoughts
  "$WRAPPER" <bot_id> test
  ```

- **Suggested order:** trace your loss pattern above and one boss game, run one baseline eval, change one behavior at a time, then do a final check in both modes.
- **Official Round 17:** integrate all bots, run `scripts/evolve-round.sh 17`, then play **1v1** and **2v2** on an unseen suite, with `hof:boss` in the field. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** To override an evolved value, change the default in `genes.rs`; the new default wins.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 7). No polling and no `sleep`.
- If you add, remove or change a strategic mode, such as a raid group, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
