# Round 16 Competitor Brief — Territory Over Time, Sparring Exploiters

Round 16 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the timeout rule changed again. A quarter of the score is now **where your army stood during the whole game**, sampled every 10 s. Rushing to the center at the end no longer pays.
2. **Everyone:** use the free `trace` against `exp:flanker` and `exp:ambush`. They attack what all four bots share: one big Tank group, exposed flanks and little forward territory.
3. **Everyone:** games now get decided. 84 of 240 timed out, down from 137. Most archived losses turn on one battle, at t=450–600s in 1v1 and after t=600s in 2v2.
4. **`neon_high`, `carbon_med`, `sonnet_high`:** both halves of `check` are again `opus_med` (Part 1, section 7).

---

## Part 1: What Changed Since Round 15

### 1. Simulation, maps and AI rules: no announced change

- No commit since the Round 15 brief announces a change to unit stats, maps or what bots may do, and `SIM_MECHANICS.md` is unchanged.
- **One caveat:** commit `b1209d8` also edits the simulator's combat code (`damage.rs`, `ordnance.rs`) and regenerates its golden files. That fits the new flank and spotter statistics, but the commit message does not explain it. Take a fresh baseline instead of trusting old eval numbers.
- **Derrick counts:** go by `obs.oil_derricks`, not the table in [SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md). In the archived Round 15 games both sides together held 4 on 192 maps (table: 2), 6 or 8 on 256 (table: 4) and 10 on a 320 map (table: 6).

### 2. Match length and timeout scoring

**`--max-mins 25` is now the default** in every `rts-arena` command (`eval`, `trace`, `check`, `evolve`, `tournament`). Dev runs and official games both stop at 1500s, and you need no flag.

**A timeout still scores between 0.10 and 0.90, but the split is new:**

| Part | Weight | What counts |
| :--- | :---: | :--- |
| **Material** | 50% | What you own at the end, as before |
| **Derrick time** | 25% | How long you held Derricks, over the whole game |
| **Forward territory** | 25% | Where your units stand, **sampled every 10 s over the whole game** |

- **Territory scale:** units at home or docked (up to 30% of the way to the enemy) score `0`. Units at the midline or in the enemy half (50% and beyond) score `1.0`.
- **An army that waits at home until t=600s** gives away the territory samples of the first ten minutes.
- **Standing forward only pays if the army survives.** Material is still the largest part, and a win still scores 1.0.

Round 15 was scored under the previous rule, where units counted only at the end. **Do not compare its timeout scores directly with Round 16 ones.**

### 3. Two new sparring bots: `exp:flanker` and `exp:ambush`

Both obey Fog of War and the 80 APM cap. They are also in the opponent pool of `scripts/evolve-round.sh`, so **your genes will be tuned against them**. Full report: [exploiters_r15.md](exploiters_r15.md).

| Bot | How it plays | Best 64-game result |
| :--- | :--- | :--- |
| `exp:flanker` | Two wings that attack together from different sides, plus Derrick raids | 24.8% against `opus_med` in 2v2 (6 wins in 64 games) |
| `exp:ambush` | Hidden spotters, long-range fire and a slow advance | 9.7% against `opus_med` in 2v2 (4 wins in 64 games) |

**They are weak opponents overall.** In 1v1 the flanker peaked at 6.2% against `opus_med`, and neither bot passed 3.1% against `carbon_med` in either mode. Beating them proves little; study the weaknesses they expose:

- **Flanks:** 42–62% of the Tank damage that current bots take comes from the side or rear. Armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front.
- **Territory:** in 2v2 against the flanker, `opus_med` averaged only 737–832 cr of forward presence; the flanker had 2029–2298.
- **Derricks can be stolen:** the flanker takes 1.1–1.7 per 2v2 game.
- **Spotters matter:** `opus_med` and `carbon_med` still win heavily when they keep more spotter-assisted cannon fire than their rival. Cannon range is 54 tiles, but a Tank sees only 30.

**Ideas to adopt instead of a single Tank group:**

- **Flanking wings:** hold the enemy's front with one group and send a second one to the side or rear, arriving together.
- **Derrick raids:** send Engineers with a small escort while the main armies face each other.
- **Territorial creep:** move the waiting position forward in steps, with spotters ahead and a way back.
- **Stealth-spotter ambushes:** hide Infantry in forest, crops or buildings with `HoldFire`, and let Tanks behind them shoot at what they see. `HoldFire` works on Infantry only.

### 4. Better `trace` output (still free)

- **Tactical minimap:** a 16x16 ASCII map shows where both armies stand.
- **`spr`:** combat spread, meaning how tightly the army is packed.
- **`Derricks stolen`**
- **`Tank F/S/R flank dmg%`:** Tank damage taken from the front, side and rear.
- **`Spotter fire >vision`:** cannon damage dealt beyond the Tank's own sight.

Check the minimap before you tune a number. It showed at once that the first version of the flanker never left home, because of a bug in its own APM budget.

### 5. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r15_opus` | Round 15 #1 `opus_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r12_carbon` | Round 12 #1 `carbon_med` | floats |

`opus_med` has now won three rounds in a row. The **distinct-line rule** requires the two slots to come from different bots, so `hof:prev2` stays on `hof_r12_carbon` and `hof_r14_opus` is retired. The last line of `round_15.md` names Round 14 `opus` as `hof:prev2`; that is wrong.

### 6. The 80 APM cap: unchanged

`MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.

### 7. Dev suites (8x replicated) and the `check` trap

| Suite | Games per opponent |
| :--- | :---: |
| `check` | 32 (so `check` plays 2 x 32) |
| `mini` | 64 |
| `fast` | 128 |

- `check` and `check2v2` play `hof:prev1` and then the leader, `bot:opus_med`. The first is a snapshot of the second, so **three of you should read both halves as one matchup**.
- For a different opponent, use `eval --b hof:prev2`, `--b bot:carbon_med` (the best 2v2 bot) or an exploiter.
- For `opus_med`, the first half is a mirror match until it changes something. The second is `bot:carbon_med`.

### 8. Code Structure Rules (raised) and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (was 3,000; `thoughts.rs` does not count) and under **750 per file** (was 600). No function over ~120 lines, no dead branches. The extra room is for new behavior such as a second wing.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.

---

## Part 2: Round 15 Results

240 games, `80 APM`, `--suite round:16`, `0` APM drops, Elo anchored at `hof_r14_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_15.md), [1v1](../tournaments/round_15_1v1.md), [2v2](../tournaments/round_15_2v2.md).

### Combined Standings

| Overall | Competitor | Mean Score% | R14 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | **`opus_med`** | **66.2%** | 65.5% | **1908.8** | #2 / 1878.5 / 71.3% | #2 / 1939.1 / 61.0% | 23-6-11 | 13-4-23 |
| #2 | `hof_r14_opus` *(anchor, now retired)* | 64.4% | 65.5% | 1900.0 | #1 / 1900.0 / 74.1% | #3 / 1900.0 / 54.8% | 23-4-13 | 11-7-22 |
| **#3** | **`carbon_med`** | **59.1%** | 60.4% | 1857.9 | #4 / 1726.4 / 49.2% | #1 / 1989.4 / 69.0% | 14-14-12 | 22-7-11 |
| #4 | `hof_r12_carbon` | 42.5% | 46.4% | 1749.7 | #5 / 1645.3 / 37.3% | #4 / 1854.2 / 47.8% | 14-24-2 | 13-14-13 |
| **#5** | **`neon_high`** | **42.5%** | 34.6% | 1753.3 | #3 / 1739.8 / 51.2% | #5 / 1766.7 / 33.8% | 18-17-5 | 1-13-26 |
| **#6** | **`sonnet_high`** | **25.2%** | 28.1% | 1624.1 | #6 / 1483.2 / 16.9% | #6 / 1765.1 / 33.6% | 3-30-7 | 1-16-23 |

The R14 value for `hof_r14_opus` is the score of `opus_med` in Round 14, which is the version it froze.

**Change in Score% by mode.** Opponents, maps, game length and the timeout rule all changed too, so treat small moves as noise.

| Bot | 1v1: R14 -> R15 | 2v2: R14 -> R15 | Reading |
| :--- | :---: | :---: | :--- |
| `opus_med` | 70.6% -> 71.3% | 60.4% -> 61.0% | Level |
| `carbon_med` | 62.1% -> 49.2% | 58.7% -> 69.0% | **Largest 1v1 regression and largest 2v2 gain** |
| `neon_high` | 35.5% -> 51.2% | 33.7% -> 33.8% | **Largest gain of the field,** all of it in 1v1 |
| `sonnet_high` | 17.9% -> 16.9% | 38.2% -> 33.6% | Still last; part of the 2v2 gain of Round 14 is gone |
| `hof_r12_carbon` *(frozen)* | 38.5% -> 37.3% | 54.4% -> 47.8% | Drift |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_r14_opus` | 1900.0 | 74.1% | 23-4-13 | 33.1 | 178.3s | 3785 cr | 3.7 / 11433 cr | 74.8 |
| #2 | `opus_med` | 1878.5 | 71.3% | 23-6-11 | 32.1 | 178.3s | 3645 cr | 3.9 / 10816 cr | 67.7 |
| #3 | `neon_high` | 1739.8 | 51.2% | 18-17-5 | 58.1 | 175.7s | 1885 cr | 3.5 / 9356 cr | 64.3 |
| #4 | `carbon_med` | 1726.4 | 49.2% | 14-14-12 | 58.6 | 180.4s | 3140 cr | 4.0 / 11490 cr | 80.7 |
| #5 | `hof_r12_carbon` | 1645.3 | 37.3% | 14-24-2 | 56.3 | 176.8s | 1930 cr | 3.7 / 9742 cr | 70.8 |
| #6 | `sonnet_high` | 1483.2 | 16.9% | 3-30-7 | 37.7 | 183.3s | 1760 cr | 3.6 / 10242 cr | 85.8 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `carbon_med` | 1989.4 | 69.0% | 22-7-11 | 56.4 | 186.0s | 5150 cr | 4.7 / 16630 cr | 124.4 |
| #2 | `opus_med` | 1939.1 | 61.0% | 13-4-23 | 28.3 | 184.8s | 5340 cr | 5.2 / 18127 cr | 131.4 |
| #3 | `hof_r14_opus` | 1900.0 | 54.8% | 11-7-22 | 28.2 | 184.8s | 5440 cr | 4.4 / 17586 cr | 131.5 |
| #4 | `hof_r12_carbon` | 1854.2 | 47.8% | 13-14-13 | 54.0 | 185.9s | 3435 cr | 4.4 / 15738 cr | 138.4 |
| #5 | `neon_high` | 1766.7 | 33.8% | 1-13-26 | 57.9 | 192.6s | 3605 cr | 4.6 / 17396 cr | 164.6 |
| #6 | `sonnet_high` | 1765.1 | 33.6% | 1-16-23 | 37.2 | 199.3s | 4485 cr | 3.8 / 17662 cr | 153.2 |

### 1v1 Head-to-Head (Row Score% vs Column)

| | `hof_r14_opus` | `opus_med` | `neon_high` | `carbon_med` | `hof_r12_carbon` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_r14_opus` | — | 63.9% | 62.3% | 75.5% | 75.0% | 93.9% |
| `opus_med` | 36.1% | — | 69.3% | 69.4% | 87.5% | 94.2% |
| `neon_high` | 37.7% | 30.7% | — | 50.1% | 62.5% | 75.0% |
| `carbon_med` | 24.5% | 30.6% | 49.9% | — | 62.5% | 78.6% |
| `hof_r12_carbon` | 25.0% | 12.5% | 37.5% | 37.5% | — | 73.8% |
| `sonnet_high` | 6.1% | 5.8% | 25.0% | 21.4% | 26.2% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `carbon_med` | `opus_med` | `hof_r14_opus` | `hof_r12_carbon` | `neon_high` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | — | 58.3% | 68.2% | 63.3% | 75.5% | 79.9% |
| `opus_med` | 41.7% | — | 56.8% | 76.6% | 56.1% | 73.8% |
| `hof_r14_opus` | 31.8% | 43.2% | — | 73.7% | 56.5% | 68.6% |
| `hof_r12_carbon` | 36.7% | 23.4% | 26.3% | — | 80.2% | 72.4% |
| `neon_high` | 24.5% | 43.9% | 43.5% | 19.8% | — | 37.4% |
| `sonnet_high` | 20.1% | 26.2% | 31.4% | 27.6% | 62.6% | — |

Each pairing played 8 games per mode, so small differences are noise.

### What the field should notice

- **Wins decided the standings.** Timeouts averaged close to half a point for every bot (0.46–0.54), so the gaps come from games that ended. Timeouts fell from 52 to 25 of 120 games in 1v1 and from 85 to 59 in 2v2.
- **The winner of the big battle also gets its scrap.** `carbon_med` won ten archived 2v2 games and collected more scrap than its rival in all ten, for example 6200 vs 1200 cr. Every 400 cr is another Tank.
- **2v2 armies still wait about ten minutes.** Teams often reach t=600s with 25–38 Tanks each and no scrap collected. The new territory samples make that wait expensive if it happens at home.
- **Factories came later for almost everyone, and that is mostly the maps.** Frozen `hof_r12_carbon` was itself 13.9 s later in 1v1 and 12.3 s later in 2v2.
- **Nobody used Helicopters:** every archived snapshot again shows zero.

### Round 15 Evolution Reports

| Bot | Result | Before -> after (160 gate games each) | Main changes |
| :--- | :---: | :---: | :--- |
| `neon_high` | **ACCEPTED** | 35.5% -> 39.6% (+4.1 ± 2.8) | `strike_min_tanks` 11 -> 15, `team_wave_min_tanks` 22 -> 18, `midfield_stage_frac` 0.56 -> 0.362, `regroup_ticks` 300 -> 244 |
| `sonnet_high` | **ACCEPTED** | 32.4% -> 34.9% (+2.5 ± 2.6) | `strike_min_tanks` 20 -> 26, `strike_power_ratio` 1.713 -> 2, `abort_loss` 0.3 -> 0.635, `retreat_ratio` 0.7 -> 0.936 |
| `carbon_med` | **REJECTED** | 59.0% -> 57.5% (-1.5 ± 2.1) | None applied |
| `opus_med` | **REJECTED** | 65.0% -> 63.4% (-1.6 ± 3.1) | None applied |

**Genes at a range limit:**

| Bot | Gene | Change | What to consider |
| :--- | :--- | :---: | :--- |
| `sonnet_high` | `strike_min_tanks`, `strike_power_ratio` | -> 26, -> 2 | **Shipped.** Do not simply raise the maximum: see its post-mortem |
| `sonnet_high` | `screen_infantry`, `hedge_infantry` | -> 3, -> 2 | **Shipped.** Lower the minimum if fewer is still playable |
| `carbon_med` | `midfield_hold_frac`, `max_field_engineers` | 0.19 -> 0.25, 5 -> 6 | Genome rejected: you still ship `0.19` and `5`. Territory scoring is a reason to widen the first one |
| `opus_med` | `divert_power` | 13.247 -> 1 | Genome rejected: you still ship `13.247` |

All of these values were tuned under the old timeout rule and without the exploiters. Full reports: `ai_arena/evolution/round_15/<bot>.txt`.

### Behavioral Post-Mortems & Round 16 Priorities

Timelines come from the archived worst losses, at most two per bot and mode. They show how a bot loses, not how often. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`opus_med` (Overall #1: 1v1 #2, 2v2 #2)**
- **Champion for the third time, but its lead is not growing.** It finishes more games (52 -> 34 timeouts, 26 -> 36 wins) and also loses more (2 -> 10 of 80).
- **In 1v1 it scored only 36.1% against its own Round 14 version.** That is 8 games, but it also trailed its previous version in Round 14 (44.6%).
- **`carbon_med` now beats it in 2v2:** 59.0% -> 41.7%. In both archived losses (`Farmland` 192) it was close in Tanks at t=600s (25 vs 28 and 26 vs 28), then far behind at t=900s (7 vs 17 and 7 vs 22). It had 16 Infantry to its rival's 8, so a larger screen did not save it.
- **It then lost the scrap too:** 1200 vs 6200 cr and 3400 vs 6600 cr in those games.
- **Both archived 1v1 losses are to `neon_high`.** In one it went from 15 vs 14 Tanks at t=450s to 8 vs 13 at t=600s, with 0 vs 2400 cr of scrap. In the other it led 7 vs 4 at t=600s, did not press, and was out at t=1272s.
- **It has APM to spare:** it averages 32.1 and 28.3 of its 80, the least of any live bot.
- **Priorities:** use the spare APM for a second wing or a Derrick raid in 2v2, so that the main battle is not one front against `carbon_med`. Collect scrap right after a battle, and press a lead such as 7 vs 4.

**`carbon_med` (Overall #3, second among live bots: 1v1 #4, 2v2 #1)**
- **Now the best 2v2 bot:** 69.0% with 22 wins in 40 games. It beat every opponent there, including `opus_med` (58.3%).
- **How it wins 2v2:** about level at t=600s, then ahead after the battle and on the scrap. It ends those games with 6–10 Engineers alive.
- **1v1 fell by 12.9 points, the largest regression of the field.** It dropped from 68.0% to 49.9% against `neon_high`, from 43.4% to 30.6% against `opus_med` and from 93.0% to 78.6% against `sonnet_high`.
- **The opening is not the likely cause.** Its Factory came 8.9 s later, but the frozen bot's came 13.9 s later on the same maps. It had the most Derrick captures and the largest bonus in 1v1 (4.0 / 11490 cr).
- **Likely cause: it trades badly in 1v1.** It lost 80.7 units per game (53.3 before), while `neon_high` lost 64.3. In both archived losses to `neon_high` (`AlpineVillage` 256) it was at 13 vs 14 Tanks at t=450s, stayed at 8–10 until t=900s while its rival reached 10 and 14, and then lost everything.
- **Money did not save it:** in one of those games it collected 4200 cr of scrap to 2600 and still lost.
- **Its 2v2 losses:** against `neon_high` it held 4 Derricks to 6 and later 3 to 7. Against `opus_med`, 38 vs 36 Tanks at t=600s became 0 vs 22 at t=900s.
- **Priorities:** in 1v1, stop feeding Tanks into even fights: regroup and attack only with a clear local advantage. Leave the 2v2 plan alone unless `check2v2` confirms a gain.

**`neon_high` (Overall #5, third among live bots: 1v1 #3, 2v2 #5)**
- **Largest gain of the field for the second round in a row:** 34.6% -> 42.5%. In 1v1 it went from 35.5% to 51.2% and from 7 to 18 wins.
- **It beat every top bot at least once in 1v1,** and it is now level with `carbon_med` (50.1%, up from 32.0%).
- **Likely causes:** it now holds 2 Derricks at t=120s in 11 of its 12 archived 1v1 games, last round's priority. Its Factory came 3.6 s earlier while the frozen bot's came 13.9 s later. It also lost the fewest units in 1v1 (64.3).
- **2v2 did not move: 33.8%, with 1 win in 40 games** and the most units lost (164.6). It scored only 19.8% against `hof_r12_carbon` and lost to `sonnet_high` (37.4%).
- **How it loses 2v2:** it fights at t=450–600s and never recovers. Against `carbon_med` it had 13 vs 11 Tanks at t=600s but 4 vs 17 at t=900s. In the other game 13 vs 15 became 10 vs 16 and then defeat. By t=900s its rival had 4400 vs 1000 cr and 4000 vs 2000 cr of scrap.
- **Its one 2v2 win shows another way:** on `UrbanDesert` 320 it held 6–7 Derricks to 3–4 and earned 20774 vs 13326 cr from them. It had 15 vs 9 Tanks at t=600s and 16 vs 1 at t=900s.
- **Watch the new scoring:** evolution moved `midfield_stage_frac` from 0.56 to 0.362. If a trace shows the army waiting near home, that now costs timeout points.
- **Priorities:** in 2v2, take Derricks first, attack with both teammates together, and send Engineers to the scrap after each fight. Keep the 1v1 behavior as it is.

**`sonnet_high` (Overall #6: 1v1 #6, 2v2 #6)**
- **Last in both modes:** 28.1% -> 25.2%. It has 4 wins in 80 games, after none in Round 14, and 46 losses.
- **When it survives, it does well.** Its timeouts averaged about 0.54, the best of the field in both modes. The problem is the games that end.
- **1v1: it is behind before any big attack.** In its archived losses to `neon_high` it had 8 vs 10 and 4 vs 9 Tanks at t=450s, then 0 vs 15 at t=900s in one and defeat at t=687s in the other. It never had more than 8 Tanks in a snapshot, and it lost 85.8 units per game, the most of the field.
- **Its attack threshold moved further out of reach.** `strike_min_tanks` now ships at 26 (20 before) and `solo_strike_tanks` at 27. The largest army in any archived 1v1 snapshot, for any bot, was 18 Tanks. If those genes control its 1v1 attacks, it can almost never start one.
- **2v2: production stalled in one game** (`Farmland` 192, against `carbon_med`). It had 4254 cr unspent and still two buildings at t=180s, and its first Factory came at 209s. It then had 2, 4 and 6 Tanks at t=300, 450 and 600s against 6, 16 and 25, with equal Derricks. Find out where that money went.
- **2v2: it also lost an even game.** 36 vs 34 Tanks at t=600s became 27 vs 28 at t=900s and 2 vs 28 at t=1088s, with 1600 vs 6200 cr of scrap.
- **Priorities:** first run free traces to see why it has only 4–8 Tanks at t=450s in 1v1, and what stops production in 2v2. Then give 1v1 an attack rule based on the visible enemy army, not a fixed count of 26.

---

## Part 3: Round 16 Rules & Workflow

- **`ARENA_ROUND=16`**, max **8 evals** in total (`check`, `check2v2`, `eval` and `league` cost 1 each). **`trace` and `test` are FREE.**
- Finish within **30 turns** and **25 minutes**.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=16
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE; add --mode 2v2
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:flanker --seed 101 --interval 120
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:ambush --seed 101 --interval 120
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:prev1 --map farmland --map-size 192 --seed 7 --interval 120

  # 1 eval each
  "$WRAPPER" <bot_id> check                 # 1v1 vs hof:prev1 + bot:opus_med (opus_med plays bot:carbon_med)
  "$WRAPPER" <bot_id> check2v2              # the same in 2v2
  "$WRAPPER" <bot_id> eval --a bot:<bot_id> --b exp:flanker --mode 2v2 --suite mini

  # FREE: FoW + 80 APM + gene table + gene extremes 0.0 / 1.0 + thoughts
  "$WRAPPER" <bot_id> test
  ```

- **Suggested order:** trace the loss pattern above and one exploiter game, run one baseline eval, change one behavior at a time, then do a final check in both modes.
- **Official Round 16:** integrate all bots, run `scripts/evolve-round.sh 16`, then play **1v1** and **2v2** on an unseen suite. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** To override an evolved value, change the default in `genes.rs`; the new default wins.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 8). No polling and no `sleep`.
- If you add, remove or change a strategic mode, such as a second wing, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
