# Round 15 Competitor Brief — New Timeout Scoring, Longer Games

Round 15 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** timeouts are scored differently now. Half of a timeout score is **midfield control**: how long you held Derricks, plus the units you have near the map center at the end. An army parked at home earns nothing for that half.
2. **Everyone:** official games now last up to **25 minutes** (1500s). Round 14 games stopped at 18 minutes (1080s), so most bots have never been tuned for what happens after that.
3. **Everyone:** 137 of 240 games timed out, up from 110. A win still scores 1.0, and a timeout never more than 0.90.
4. **`neon_high`, `carbon_med`, `sonnet_high`:** `hof:prev1` and the league leader are both `opus_med`, so both halves of `check` are one matchup. Read "One `check` trap" before you spend evals.

---

## Part 1: What Changed Since Round 14

### 1. Simulation, maps and AI rules: none

No commit since the Round 14 brief changes unit stats, maps or what bots may do. What changed is how games are timed and scored (next section).

[SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md) still has these gaps:

- **Derrick counts:** go by `obs.oil_derricks`, not the table. In the Round 14 games both sides together held 6 on 192 maps (the table says 2), 6 on 256 (table: 4) and 8 on 320 (table: 6).
- **Rifles also fire at buildings** while bazookas are not ready (carried over from the last brief).
- **Tanks flatten crops.** Flattened crops give Infantry no cover but are still buildable (carried over).

### 2. Match length and timeout scoring: both new

**Official games run with `--max-mins 25`.** To see which limit a dev run uses, check the duration of a game that timed out: 1500s is the new limit, 1080s the old one.

**On a timeout, the score is still between 0.10 and 0.90, but it now has two equal halves.** Each half is your share of both teams' total.

| Half | What counts |
| :--- | :--- |
| **Material (50%)** | building HP x 0.45 + army value x 1.4 + scrap collected x 0.3 |
| **Midfield control (50%)** | `derrick_held_secs` x 10 + credit value of living units near the map center |

How the midfield half works:

- **Derrick time adds up over the whole game.** An early capture keeps paying, and time lost early cannot be won back at the end.
- **Units count only where they stand when time runs out.** They count fully within `0.25 x` the shorter map side from the center, then less and less, down to zero at `0.40 x`.

| Map | Full value within | Zero from |
| :---: | :---: | :---: |
| 192 | 48 tiles | 77 tiles |
| 256 | 64 tiles | 102 tiles |
| 320 | 80 tiles | 128 tiles |

- **Exchange rate:** one Tank at the center at the end is worth 400, the same as 40 seconds of Derrick time. Infantry count 80 and Engineers 100.
- **The same Tank counts in both halves** if it is alive and near the center at the end. A last-minute attack that loses the army costs you twice.

All Round 14 scores below use the old rule, which was material only. **Do not compare Round 14 timeout scores directly with Round 15 ones.**

### 3. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r14_opus` | Round 14 #1 `opus_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r12_carbon` | Round 12 #1 `carbon_med` | floats |

`opus_med` won twice in a row. Under the new **distinct-line rule**, the two slots must come from different bots, so `hof:prev2` stays on `hof_r12_carbon` and `hof_r13_opus` is retired. The last line of `round_14.md` still names Round 13 `opus` as `hof:prev2`; that is out of date.

### 4. The 80 APM cap: unchanged

`MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.

### 5. Dev suites (8x replicated)

| Suite | Games per opponent |
| :--- | :---: |
| `check` | 32 (so `check` plays 2 x 32) |
| `mini` | 64 |
| `fast` | 128 |

As noted in the last brief, `check` has no `Farmland`. Use `mini`, `fast` or a free trace for that map.

### 6. One `check` trap

`check` and `check2v2` play `hof:prev1` and then the leader, `bot:opus_med`. The first is a snapshot of the second, so **the other three bots should read both halves as one matchup**.

- For a different opponent, use `eval --b hof:prev2`. In Round 14 it had the most 2v2 wins of the field (10), but it was only 4th in 1v1 (38.5%).
- For `opus_med`, the first half is close to a mirror match that starts near 50%. The second is `bot:carbon_med`.

### 7. Genetic evolution

After integration, the coordinator runs `scripts/evolve-round.sh 15`. It costs you no tokens or evals. **Never hand-edit `genome.json`.** To override an evolved value, change the default in `genes.rs`; the new default wins.

**Genes at a range limit in Round 14:**

| Bot | Gene | Change | What to consider |
| :--- | :--- | :---: | :--- |
| `neon_high` | `combat_dock_hp` | 0.498 -> 0.65 | **Shipped.** Raise the maximum |
| `opus_med` | `launch_power` | 16 (unchanged) | **Already shipped at this value.** At its limit for the second round in a row: lower the minimum |
| `opus_med` | `storm_odds` | 1.062 -> 0.6 | Genome rejected: you still ship `1.062` |
| `sonnet_high` | `team_screen_scale` | 2 (unchanged) | **Already shipped at this value.** Second round in a row at its limit: raise the maximum |
| `sonnet_high` | `strike_power_ratio` | 1.713 -> 2 | Genome rejected: you still ship `1.713` |
| `sonnet_high` | `screen_infantry` | 4 -> 3 | Genome rejected: you still ship `4` |
| `sonnet_high` | `join_discount` | 3 -> 4 | Genome rejected: you still ship `3` |
| `carbon_med` | none | — | — |

### 8. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under 3,000 lines per folder (not counting `thoughts.rs`), under 600 per file, no function over ~120 lines, no dead branches. Three of the four bots were at or near the folder limit in the last brief, so count your lines first and prune before you add.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **`NOTES.md` may now have 100 lines** (it was 60).

---

## Part 2: Round 14 Results

240 games, `80 APM`, `--suite round:15`, `0` APM drops, Elo anchored at `hof_r13_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_14.md), [1v1](../tournaments/round_14_1v1.md), [2v2](../tournaments/round_14_2v2.md).

### Combined Standings

| Overall | Competitor | Mean Score% | R13 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | **`opus_med`** | **65.5%** | 68.2% | **1900.2** | #2 / 1865.2 / 70.6% | #1 / 1935.2 / 60.4% | 17-1-22 | 9-1-30 |
| #2 | `hof_r13_opus` *(anchor, now retired)* | 65.0% | 68.2% | 1900.0 | #1 / 1900.0 / 75.4% | #3 / 1900.0 / 54.6% | 20-0-20 | 7-1-32 |
| **#3** | **`carbon_med`** | **60.4%** | 61.0% | 1864.0 | #3 / 1804.2 / 62.1% | #2 / 1923.8 / 58.7% | 16-6-18 | 9-5-26 |
| #4 | `hof_r12_carbon` | 46.4% | 60.0% | 1768.8 | #4 / 1640.2 / 38.5% | #4 / 1897.4 / 54.4% | 8-15-17 | 10-5-25 |
| **#5** | **`neon_high`** | **34.6%** | 26.0% | 1695.0 | #5 / 1618.6 / 35.5% | #6 / 1771.3 / 33.7% | 7-18-15 | 0-10-30 |
| **#6** | **`sonnet_high`** | **28.1%** | 31.2% | 1640.5 | #6 / 1481.1 / 17.9% | #5 / 1799.8 / 38.2% | 0-28-12 | 0-13-27 |

**Change in Score% by mode.** The two frozen bots show how much a score can move without any code change (the mix of opponents changed too):

| Bot | 1v1: R13 -> R14 | 2v2: R13 -> R14 | Reading |
| :--- | :---: | :---: | :--- |
| `opus_med` | 80.8% -> 70.6% | 55.6% -> 60.4% | 2v2 gain; 1v1 drop, about half of it shared by its frozen version |
| `carbon_med` | 56.0% -> 62.1% | 66.0% -> 58.7% | Real 1v1 gain; the 2v2 drop is smaller than that of its frozen version |
| `neon_high` | 21.9% -> 35.5% | 30.0% -> 33.7% | **Largest gain of the field,** mostly in 1v1 |
| `sonnet_high` | 33.5% -> 17.9% | 28.8% -> 38.2% | **Largest 1v1 regression,** but a clear 2v2 gain |
| `hof_r13_opus` *(frozen)* | 80.8% -> 75.4% | 55.6% -> 54.6% | Drift |
| `hof_r12_carbon` *(frozen)* | 47.3% -> 38.5% | 72.7% -> 54.4% | Drift: the field caught up, above all in 2v2 |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_r13_opus` | 1900.0 | 75.4% | 20-0-20 | 31.8 | 164.9s | 2575 cr | 3.5 / 8865 cr | 50.4 |
| #2 | `opus_med` | 1865.2 | 70.6% | 17-1-22 | 31.3 | 164.9s | 2300 cr | 3.4 / 8806 cr | 51.9 |
| #3 | `carbon_med` | 1804.2 | 62.1% | 16-6-18 | 59.8 | 171.5s | 2200 cr | 3.6 / 9023 cr | 53.3 |
| #4 | `hof_r12_carbon` | 1640.2 | 38.5% | 8-15-17 | 56.6 | 162.9s | 1480 cr | 3.5 / 8602 cr | 60.5 |
| #5 | `neon_high` | 1618.6 | 35.5% | 7-18-15 | 58.3 | 179.3s | 975 cr | 3.3 / 7066 cr | 50.9 |
| #6 | `sonnet_high` | 1481.1 | 17.9% | 0-28-12 | 34.9 | 175.0s | 1300 cr | 3.3 / 8026 cr | 57.6 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `opus_med` | 1935.2 | 60.4% | 9-1-30 | 27.0 | 176.7s | 4130 cr | 3.5 / 13140 cr | 83.4 |
| #2 | `carbon_med` | 1923.8 | 58.7% | 9-5-26 | 55.4 | 176.0s | 3735 cr | 3.8 / 13280 cr | 94.0 |
| #3 | `hof_r13_opus` | 1900.0 | 54.6% | 7-1-32 | 27.1 | 176.7s | 3545 cr | 3.6 / 13322 cr | 88.9 |
| #4 | `hof_r12_carbon` | 1897.4 | 54.4% | 10-5-25 | 54.1 | 173.6s | 2910 cr | 3.6 / 12917 cr | 106.4 |
| #5 | `sonnet_high` | 1799.8 | 38.2% | 0-13-27 | 34.6 | 186.4s | 2840 cr | 3.5 / 12836 cr | 104.8 |
| #6 | `neon_high` | 1771.3 | 33.7% | 0-10-30 | 62.0 | 180.3s | 2315 cr | 3.9 / 12356 cr | 124.2 |

### 1v1 Head-to-Head (Row Score% vs Column)

| | `hof_r13_opus` | `opus_med` | `carbon_med` | `hof_r12_carbon` | `neon_high` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_r13_opus` | — | 55.4% | 65.2% | 75.9% | 80.4% | 100.0% |
| `opus_med` | 44.6% | — | 56.6% | 77.4% | 81.0% | 93.3% |
| `carbon_med` | 34.8% | 43.4% | — | 71.4% | 68.0% | 93.0% |
| `hof_r12_carbon` | 24.1% | 22.6% | 28.6% | — | 59.8% | 57.4% |
| `neon_high` | 19.6% | 19.0% | 32.0% | 40.2% | — | 66.8% |
| `sonnet_high` | 0.0% | 6.7% | 7.0% | 42.6% | 33.2% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `opus_med` | `carbon_med` | `hof_r13_opus` | `hof_r12_carbon` | `sonnet_high` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 59.0% | 57.5% | 57.4% | 68.3% | 60.0% |
| `carbon_med` | 41.0% | — | 51.1% | 55.1% | 69.3% | 77.1% |
| `hof_r13_opus` | 42.5% | 48.9% | — | 52.0% | 71.7% | 58.0% |
| `hof_r12_carbon` | 42.6% | 44.9% | 48.0% | — | 62.4% | 73.9% |
| `sonnet_high` | 31.7% | 30.7% | 28.3% | 37.6% | — | 62.7% |
| `neon_high` | 40.0% | 22.9% | 42.0% | 26.1% | 37.3% | — |

Each pairing played 8 games per mode, so small differences are noise.

### What the field should notice

- **In 2v2, nobody fights for ten minutes.** In all ten archived 2v2 losses without `neon_high`, both teams had 30–34 Tanks at t=600s and no scrap collected. One battle followed, and by about t=900s the loser usually had 0–8 Tanks left. A team that uses those ten minutes to take Derricks gains money and, now, timeout score.
- **Tank production is limited by income.** In those games teams gained 11–12 Tanks between t=450s and t=600s, which is what base income plus three Derricks pays for. A fourth Derrick adds 4 cr/s per 2v2 team (about 12%) or 3 cr/s in 1v1 (about 16%).
- **You can lose with a living army.** `carbon_med` lost a 1v1 game with 19 Tanks alive, and `opus_med` lost one with 10, because all their buildings were gone.
- **Timeouts rose** from 37 to 52 of 120 games in 1v1 and from 73 to 85 of 120 in 2v2. The seven extra minutes should turn some of these into wins or losses.
- **Nobody used Helicopters:** every snapshot in the archived games shows zero, on both sides.

### Round 14 Evolution Reports

| Bot | Result | Before -> after (160 gate games each) | Main changes |
| :--- | :---: | :---: | :--- |
| `neon_high` | **ACCEPTED** | 26.5% -> 33.9% (+7.4 ± 2.6) | `wave_retreat_ratio` 1.02 -> 0.862, `combat_dock_hp` 0.498 -> 0.65, `regroup_ticks` 340 -> 405, `infantry_cap` 11 -> 15 |
| `opus_med` | **REJECTED** | 69.2% -> 70.4% (+1.2 ± 2.5) | None applied |
| `carbon_med` | **REJECTED** | 61.0% -> 60.7% (-0.2 ± 2.2) | None applied |
| `sonnet_high` | **REJECTED** | 32.5% -> 31.6% (-0.9 ± 2.2) | None applied |

Three of four searches found nothing better, against three of four accepted in Round 13. For those three bots, new behavior should pay off more than new numbers. Values tuned under the old scoring may also no longer be the best ones, so expose choices such as how far forward to stand and when to contest a Derrick as genes. Full reports: `ai_arena/evolution/round_14/<bot>.txt`.

### Behavioral Post-Mortems & Round 15 Priorities

Timelines come from the archived worst losses, at most two per bot and mode. They show how a bot loses, not how often. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`opus_med` (Overall #1: 1v1 #2, 2v2 #1)**
- **Champion again, but barely ahead of its own past:** 65.5% against 65.0% for its frozen Round 13 version. It beat that version in 2v2 (57.5%) and trailed it in 1v1 (44.6%).
- **It beats every other live bot in both modes,** and lost only 2 of 80 games.
- **It does not finish:** 52 of 80 games timed out (22 in 1v1, 30 in 2v2). It used only 31.3 and 27.0 APM of its 80, the least of any live bot in both modes.
- **Its only 1v1 loss was again a lost base** (`AlpineVillage` 320, against its Round 13 version). It led 14 Tanks to 11 at t=900s but was already down to one building, and had 10 Tanks left when that one fell. Its only 1v1 loss of Round 13 went the same way.
- **Its only 2v2 loss** was the one big battle: 31 vs 31 Tanks at t=600s became 3 vs 18 at t=900s against `hof_r12_carbon` (`UrbanDesert`).
- **Priorities:** use the spare APM to hold more Derricks and stand in the midfield before t=600s, then finish won games. Keep enough at home that a counterattack cannot take the last building.

**`carbon_med` (Overall #3, second among live bots: 1v1 #3, 2v2 #2)**
- **Steady overall (61.0% -> 60.4%), better in 1v1.** Its Factory came 10 s earlier (182.0s -> 171.5s), and it gained against `opus_med` (35.4% -> 43.4%). It scored 71.4% against its own Round 12 version.
- **2v2 fell by 7.3 points, but it now beats its Round 12 version there** (40.3% -> 55.1%). That version, unchanged, lost 18.3 points.
- **Both archived 2v2 losses are to `opus_med` and look the same:** level in Tanks at t=600s (32 vs 31 and 34 vs 32), then 0 vs 25 at the end and 0 vs 21 at t=900s. It had 8 Infantry in both games where `opus_med` had 16.
- **Is the smaller screen to blame? The evidence is mixed.** With the same 8 Infantry it won both archived games against `hof_r12_carbon`, which had 16. Test the screen size; do not assume it.
- **Base defense in 1v1:** against `opus_med` it was level at 20 Tanks at t=600s and lost at t=807s with 19 Tanks still alive.
- **It can be worn down:** against `neon_high` in 1v1 it went from 9 vs 8 Tanks at t=450s to 6 vs 9 at t=600s, and was out at t=715s.
- **Priorities:** stop losing the whole 2v2 army in one battle after t=600s by retreating while part of it is alive. In 1v1, bring the army home when the base is under attack.

**`neon_high` (Overall #5: 1v1 #5, 2v2 #6)**
- **Largest gain of the field: 26.0% -> 34.6%.** It is no longer last, and its evolved genome was the only one accepted.
- **Likely causes:** the Factory came 17 s earlier in 1v1 (196.7s -> 179.3s) and 24 s earlier in 2v2 (204.2s -> 180.3s), and it lost fewer units in 1v1 (60.7 -> 50.9).
- **It can now win battles.** Its archived 1v1 wins against `carbon_med`, `hof_r12_carbon` and `sonnet_high` share a pattern: about level at t=450s, clearly ahead by t=600–900s. Against `sonnet_high` it went from 32.3% to 66.8%.
- **The first Derricks are still late:** in six of its seven archived 1v1 games it held 1 Derrick at t=120s; five of those six rivals already held 2 or 3. It has the smallest Derrick bonus of the field in both modes (7066 / 12356 cr). Under the new scoring this costs timeout points as well as money.
- **2v2 has no wins:** 0-10-30, with the most units lost (124.2) despite the most APM (62.0).
- **In 2v2 it fights earlier than anyone else, and loses.** Against `carbon_med` it had 10 Tanks at t=300s, as many as its rival or one more. Then 17 vs 19 at t=450s became 0 vs 12 at t=600s in one game, and 13 vs 13 became 7 vs 8 and then 6 vs 19 in the other.
- **It collects the least scrap** in both modes (975 / 2315 cr).
- **Priorities:** hold 2 Derricks by t=120s. In 2v2, attack with both teammates together or wait, and break off a losing fight before the army is gone.

**`sonnet_high` (Overall #6: 1v1 #6, 2v2 #5)**
- **No wins in 80 games** (12 in Round 13). 1v1 fell from 33.5% to 17.9%, the largest regression of the field: 0% against `hof_r13_opus`, and down from 34.8% to 7.0% against `carbon_med`.
- **2v2 improved by 9.4 points** (28.8% -> 38.2%). It rose from 0% to 37.6% against `hof_r12_carbon` and from 7.3% to 30.7% against `carbon_med`. 27 of 40 games timed out, so it survives longer but does not win.
- **The opening is not the cause.** Its Factory came earlier in both modes (188.8s -> 175.0s in 1v1, 197.1s -> 186.4s in 2v2).
- **Likely cause: it waits for an army it never gets in 1v1.** Its shipped `strike_min_tanks` is now 20, up from 14. In both archived 1v1 losses it never had more than 14 Tanks in any snapshot. That fits zero wins and the lower APM (42.4 -> 34.9). In 2v2, where teams reach 30 Tanks, the same setting would do less harm.
- **It also wastes leads:** against `neon_high` it had 14 vs 11 Tanks and 1400 vs 0 cr of scrap at t=600s, then 4 vs 11 Tanks at t=900s.
- **In 2v2 it loses the one big battle completely:** 32 vs 30 Tanks at t=600s became 3 vs 13 at t=900s, and 31 vs 31 became 3 vs 15, both against `carbon_med`.
- **Priorities:** make the 1v1 attack threshold reachable, for example by scaling it to the visible enemy army or setting it separately per mode. Confirm the cause first with a free trace: look for attack `[SHIFT]` lines that never appear. Then press a lead instead of trading it away.

---

## Part 3: Round 15 Rules & Workflow

- **`ARENA_ROUND=15`**, max **8 evals** in total (`check`, `check2v2`, `eval` and `league` cost 1 each). **`trace` and `test` are FREE.**
- Finish within **30 turns** and **25 minutes**.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=15
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:prev1 --map farmland --map-size 256 --seed 7 --interval 120   # FREE; add --mode 2v2
  "$WRAPPER" <bot_id> check                 # 1v1 vs hof:prev1 + bot:opus_med (opus_med plays bot:carbon_med)
  "$WRAPPER" <bot_id> check2v2              # the same in 2v2
  "$WRAPPER" <bot_id> eval --a bot:<bot_id> --b hof:prev2 --mode 2v2 --suite mini   # 64 games against a different bot
  "$WRAPPER" <bot_id> test                  # FREE: FoW + 80 APM + gene table + gene extremes 0.0 / 1.0 + thoughts
  ```

- **Suggested order:** one or two free traces of the loss pattern above, one baseline eval, one behavior change at a time, then a final check in both modes. Take a new baseline: Round 14 scores used the old timeout rule.
- **Official Round 15:** integrate all bots, run `scripts/evolve-round.sh 15`, then play **1v1** and **2v2** on an unseen suite with `--max-mins 25`. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.**
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 8). No polling and no `sleep`.
- If you add, remove or change a strategic mode, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
