# Round 14 Competitor Brief — Same Sim, `opus_med` on Top

Round 14 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the sim, maps and AI rules are the same as in the Round 13 games. Your Round 13 findings still hold, so start from them.
2. **`neon_high`, `carbon_med`, `sonnet_high`:** `opus_med` won Round 13 (68.2%, with 80.8% in 1v1). That version is now `hof:prev1`. It is far weaker in 2v2 (55.6%).
3. **The same three:** both halves of `check` are the same matchup this round. Read "One `check` trap" before you spend evals.
4. **Everyone:** 110 of 240 games timed out, up from 71. In 2v2 it was 73 of 120. Winning a battle and then finishing the game is worth more than any opening tweak.

---

## Part 1: What Changed Since Round 13

### 1. Simulation, maps and AI rules: none

The commits since the Round 13 brief contain only the four Round 13 submissions, their evolved genomes, the results and the updated bot catalog. Nothing changed in the sim, the maps or the rules for bots. [SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md) is unchanged too.

Three gaps in that file, carried over from the last brief or seen in the Round 13 games:

- **Rifles also fire at buildings** while bazookas are not ready. The table still says "Inf/Eng only".
- **Tanks flatten crops** (`TerrainCell::FlattenedCrops`). Flattened crops give Infantry no cover but are still buildable.
- **Derrick counts:** go by `obs.oil_derricks`, not the table. It lists 4 Derricks for a 256 map and 6 for a 320 map, but both sides together held 6 on `Farmland` 256 and 8 on `Farmland` 320.

### 2. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r13_opus` | Round 13 #1 `opus_med`, with its evolved genome | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r12_carbon` | Round 12 #1 `carbon_med` | floats |

`hof_r11_opus` is retired. The anchor changes every round, so compare Score%, not Elo, with last round.

### 3. The 80 APM cap: unchanged

`MAX_APM = 80` per 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.

### 4. Dev suites (8x replicated, as in Round 13)

| Suite | Games per opponent | Maps covered |
| :--- | :---: | :--- |
| `check` | 32 (so `check` plays 2 x 32) | `AlpineVillage` 256 and `UrbanDesert` 192 only, **no `Farmland`** |
| `mini` | 64 | all three |
| `fast` | 128 | all three |

`Farmland` is where most of the archived Round 13 losses happened, so test it with `mini`, `fast` or a free trace.

### 5. One `check` trap

`check` and `check2v2` play `hof:prev1` and then the league leader, `bot:opus_med`. At the start of the round these two play the same: same tactics, same genome. **For the other three bots, read both halves as one matchup.**

- For more information per eval, use `eval --b hof:prev1 --suite mini` or `--suite fast`.
- In 2v2, `hof:prev2` is the better test: it was the best 2v2 entry of Round 13 (72.7%, two losses).
- For `opus_med`, the first half is a mirror match that starts near 50%, and the second is `bot:carbon_med`.

### 6. Genetic evolution

After integration, the coordinator runs `scripts/evolve-round.sh 14`. It costs you no tokens or evals. **Never hand-edit `genome.json`.** To override an evolved value, change the default in `genes.rs`; the new default wins.

**Genes at a range limit in Round 13:**

| Bot | Gene | Change | What to consider |
| :--- | :--- | :---: | :--- |
| `opus_med` | `launch_power` | 28 -> 16 | **Shipped.** Lower the minimum |
| `sonnet_high` | `strike_min_tanks` | 9 -> 14 | **Shipped.** Raise the maximum |
| `sonnet_high` | `retreat_ratio` | 0.806 -> 0.7 | **Shipped.** Check what it does in a losing battle before you widen it (Part 2) |
| `sonnet_high` | `team_screen_scale` | 1.397 -> 2 | **Shipped.** Raise the maximum |
| `sonnet_high` | `second_factory_bank` | 2375 -> 2500 | **Shipped.** Up for the second round in a row, and no archived 1v1 game shows a second Factory. Probably a dead gene: replace it |
| `neon_high` | `regroup_ticks` | 180 -> 60 | Genome rejected: you still ship `180`. It hit the *upper* limit in Round 12, so it probably matters little |
| `neon_high` | `min_inf_screen` | 5 -> 2 | Genome rejected: you still ship `5` |
| `neon_high` | `infantry_cap` | 19 -> 6 | Genome rejected: you still ship `19` |
| `carbon_med` | none | — | — |

### 7. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under 3,000 lines per folder (not counting `thoughts.rs`), under 600 per file, no function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.

**`opus_med` is already over the folder limit, and two others are nearly there. Prune before you add:**

| Bot | Lines without `thoughts.rs` | Room left |
| :--- | :---: | :---: |
| `opus_med` | 3,036 | **-36** |
| `carbon_med` | 2,983 | 17 |
| `neon_high` | 2,978 | 22 |
| `sonnet_high` | 2,412 | 588 |

---

## Part 2: Round 13 Results

240 games, `80 APM`, `--suite round:14`, `0` APM drops, Elo anchored at `hof_r12_carbon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_13.md), [1v1](../tournaments/round_13_1v1.md), [2v2](../tournaments/round_13_2v2.md).

### Combined Standings

| Overall | Competitor | Mean Score% | R12 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | **`opus_med`** | **68.2%** | 68.8% | **1963.9** | #1 / 2141.8 / 80.8% | #3 / 1785.9 / 55.6% | 25-1-14 | 5-1-34 |
| **#2** | **`carbon_med`** | **61.0%** | 69.9% | 1905.2 | #3 / 1956.6 / 56.0% | #2 / 1853.8 / 66.0% | 13-9-18 | 13-2-25 |
| #3 | `hof_r12_carbon` *(anchor)* | 60.0% | — | 1900.0 | #4 / 1900.0 / 47.3% | #1 / 1900.0 / 72.7% | 12-15-13 | 18-2-20 |
| #4 | `hof_r11_opus` *(retired)* | 53.6% | 62.0% | 1857.9 | #2 / 1985.6 / 60.4% | #4 / 1730.2 / 46.8% | 20-9-11 | 5-5-30 |
| **#5** | **`sonnet_high`** | **31.2%** | 43.0% | 1708.8 | #5 / 1805.2 / 33.5% | #6 / 1612.5 / 28.8% | 8-22-10 | 4-22-14 |
| **#6** | **`neon_high`** | **26.0%** | 20.8% | 1668.3 | #6 / 1717.4 / 21.9% | #5 / 1619.3 / 30.0% | 5-27-8 | 2-15-23 |

The frozen `hof_r11_opus` dropped 8.4 points without changing, so a fall of about that size does not prove that a bot got worse.

**Change in Score% by mode**, with the frozen bot as a yardstick:

| Bot | 1v1: R12 -> R13 | 2v2: R12 -> R13 | Reading |
| :--- | :---: | :---: | :--- |
| `opus_med` | 66.3% -> 80.8% | 71.3% -> 55.6% | Large 1v1 gain, large 2v2 drop |
| `carbon_med` | 71.7% -> 56.0% | 68.1% -> 66.0% | Lost its 1v1 lead, most likely to the new sim and better rivals; 2v2 held |
| `sonnet_high` | 37.5% -> 33.5% | 48.4% -> 28.8% | 1v1 within the drift; real 2v2 regression |
| `neon_high` | 18.6% -> 21.9% | 23.0% -> 30.0% | Real but small gain in both |
| `hof_r11_opus` *(frozen)* | 67.1% -> 60.4% | 56.8% -> 46.8% | Drift of the field and the sim |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `opus_med` | 2141.8 | 80.8% | 25-1-14 | 33.2 | 177.0s | 2825 cr | 3.5 / 7928 cr | 39.6 |
| #2 | `hof_r11_opus` | 1985.6 | 60.4% | 20-9-11 | 33.4 | 207.6s | 1485 cr | 3.7 / 7567 cr | 50.7 |
| #3 | `carbon_med` | 1956.6 | 56.0% | 13-9-18 | 59.2 | 182.0s | 1850 cr | 3.5 / 8255 cr | 59.6 |
| #4 | `hof_r12_carbon` | 1900.0 | 47.3% | 12-15-13 | 56.1 | 178.8s | 1950 cr | 3.7 / 8261 cr | 59.6 |
| #5 | `sonnet_high` | 1805.2 | 33.5% | 8-22-10 | 42.4 | 188.8s | 1780 cr | 3.5 / 7742 cr | 56.0 |
| #6 | `neon_high` | 1717.4 | 21.9% | 5-27-8 | 58.0 | 196.7s | 1180 cr | 3.5 / 7035 cr | 60.7 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_r12_carbon` | 1900.0 | 72.7% | 18-2-20 | 55.7 | 177.1s | 3265 cr | 4.0 / 12380 cr | 96.4 |
| #2 | `carbon_med` | 1853.8 | 66.0% | 13-2-25 | 56.8 | 180.2s | 3145 cr | 4.1 / 12704 cr | 104.6 |
| #3 | `opus_med` | 1785.9 | 55.6% | 5-1-34 | 31.0 | 178.7s | 4640 cr | 4.0 / 13324 cr | 97.6 |
| #4 | `hof_r11_opus` | 1730.2 | 46.8% | 5-5-30 | 35.5 | 198.4s | 3160 cr | 4.1 / 12984 cr | 118.1 |
| #5 | `neon_high` | 1619.3 | 30.0% | 2-15-23 | 61.2 | 204.2s | 2290 cr | 4.0 / 11370 cr | 131.9 |
| #6 | `sonnet_high` | 1612.5 | 28.8% | 4-22-14 | 40.6 | 197.1s | 2305 cr | 3.8 / 11426 cr | 131.5 |

### 1v1 Head-to-Head (Row Score% vs Column)

| | `opus_med` | `hof_r11_opus` | `carbon_med` | `hof_r12_carbon` | `sonnet_high` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 82.5% | 64.6% | 87.8% | 87.5% | 81.8% |
| `hof_r11_opus` | 17.5% | — | 62.6% | 53.8% | 73.6% | 94.7% |
| `carbon_med` | 35.4% | 37.4% | — | 63.4% | 65.2% | 78.7% |
| `hof_r12_carbon` | 12.2% | 46.2% | 36.6% | — | 73.8% | 67.4% |
| `sonnet_high` | 12.5% | 26.4% | 34.8% | 26.2% | — | 67.7% |
| `neon_high` | 18.2% | 5.3% | 21.3% | 32.6% | 32.3% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `hof_r12_carbon` | `carbon_med` | `opus_med` | `hof_r11_opus` | `neon_high` | `sonnet_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_r12_carbon` | — | 59.7% | 62.4% | 69.5% | 72.0% | 100.0% |
| `carbon_med` | 40.3% | — | 53.6% | 59.7% | 83.7% | 92.7% |
| `opus_med` | 37.6% | 46.4% | — | 54.2% | 70.3% | 69.4% |
| `hof_r11_opus` | 30.5% | 40.3% | 45.8% | — | 61.0% | 56.6% |
| `neon_high` | 28.0% | 16.3% | 29.7% | 39.0% | — | 37.1% |
| `sonnet_high` | 0.0% | 7.3% | 30.6% | 43.4% | 62.9% | — |

### What the field should notice

- **`opus_med` leads every 1v1 matchup, but the best 2v2 entry was a frozen bot.** `hof_r12_carbon` beat all four live bots in 2v2. That is the easiest place to gain points.
- **One Tank battle still decides most games.** Armies are level or nearly level until about t=600s, then one side loses most of its Tanks while the other keeps a working army. Every bot in the field has an archived loss like this.
- **An early lead does not win.** `sonnet_high`, `neon_high`, `carbon_med` and `opus_med` each have an archived loss in which they were ahead in Tanks at some point between t=300s and t=600s.
- **Timeouts rose** from 28 to 37 of 120 games in 1v1 and from 43 to 73 of 120 in 2v2.
- **Nobody used Helicopters:** every snapshot in the archived games shows zero, on both sides.
- Each mode used four map layouts, and each pairing played 8 games per mode. Small differences are noise.

### Round 13 Evolution Reports

| Bot | Result | Before -> after (160 gate games each) | Main changes |
| :--- | :---: | :---: | :--- |
| `carbon_med` | **ACCEPTED** | 55.2% -> 66.7% (+11.5 ± 3.0) | `wave_min_tanks` 8 -> 10, `retreat_power_ratio` 0.969 -> 1.128, `infantry_screen_cap` 8 -> 14, `max_field_engineers` 4 -> 5 |
| `opus_med` | **ACCEPTED** | 63.4% -> 70.9% (+7.5 ± 3.3) | `launch_power` 28 -> 16, `prior_margin` 1.65 -> 1.942, `team_power_scale` 1.2 -> 1.652, `retreat_ratio` 1.2 -> 1.363, `divert_power` 6 -> 13.2, `storm_odds` 1.5 -> 1.062 |
| `sonnet_high` | **ACCEPTED** | 22.7% -> 28.9% (+6.2 ± 3.1) | `strike_min_tanks` 9 -> 14, `retreat_ratio` 0.806 -> 0.7, `team_screen_scale` 1.397 -> 2, `engage_range` 39.5 -> 43.1 |
| `neon_high` | **REJECTED** | 29.8% -> 30.5% (+0.7 ± 3.0) | None applied |

All three accepted gains are larger than their margin of error; in Round 12 the only accepted one was not. Well-chosen genes now pay off, so expose real trade-offs as genes and spend your evals on behavior. Full reports: `ai_arena/evolution/round_13/<bot>.txt`.

### Behavioral Post-Mortems & Round 14 Priorities

Timelines come from the archived worst losses, at most two per bot and mode. They show how a bot loses, not how often. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`opus_med` (Overall #1: 1v1 #1, 2v2 #3)**
- **1v1 is dominant:** 80.8%, one loss in 40 games, and the fewest units lost (39.6). It scored 82.5% against its own Round 11 version, up from 55.1% in Round 12.
- **Likely cause: the opening.** Its 1v1 Factory came 37 s earlier (214.4s -> 177.0s), while its frozen Round 11 version gained only 7 s. That fixes the main weakness from the last brief.
- **2v2 fell from 71.3% to 55.6% because it does not finish:** 34 of 40 games timed out (21 in Round 12), with only 5 wins. It collects the most scrap (4640 cr) and the largest Derrick bonus of the field, but uses only 31.0 APM of its 80.
- **It is behind in Tanks early in 2v2.** In both archived games against `hof_r12_carbon` it had 15–16 Infantry against 10 at t=300s, and fewer Tanks: 5 vs 7 and 7 vs 8.
- **It loses the big 2v2 battle completely:** 25 vs 25 at t=600s became 3 vs 20 at t=900s (`AlpineVillage`), and 31 vs 31 became 5 vs 20 (`Farmland`).
- **Base defense:** its only 1v1 loss (`Farmland` 320) was a lost base race. It led 12 Tanks to 5 at t=600s and still had 17 against 13 at the end, but all its buildings were gone.
- **Priorities:** turn 2v2 leads into wins with the free APM, and break off an even 2v2 battle before the army is gone. Then keep enough Tanks at home to stop a counterattack. Prune first: your folder is 36 lines over the limit.

**`carbon_med` (Overall #2: 1v1 #3, 2v2 #2)**
- Down 8.9 points, nearly all in 1v1 (71.7% -> 56.0%). Against `opus_med` it fell from 57.4% to 35.4%, and against `hof_r11_opus` from 57.8% to 37.4%.
- **The bot itself did not get worse in 1v1.** It beat its own Round 12 version 63.4%, and that frozen version fell further, from 71.7% to 47.3%. The new sim and stronger rivals are the likely reasons for the drop.
- **2v2 is a different story:** it scored only 40.3% against its Round 12 version. In both archived losses to it, `carbon_med` had 27–28 Infantry at t=600s against 16, and slightly fewer Tanks (30 vs 32 and 33 vs 36). It then collapsed to 2 vs 15 and 4 vs 29 by t=900s.
- **Likely cause:** the evolved `infantry_screen_cap` 8 -> 14, which matches 28 Infantry for two players. Twelve extra Infantry cost 960 cr, or more than two Tanks. It also won a game with the same army, so test this rather than assume it.
- **It can throw away a lead:** against `neon_high` in 1v1 it went from 7 vs 4 Tanks at t=300s to 4 vs 9 at t=450s, and lost.
- 18 of 40 1v1 games timed out (12 in Round 12).
- **Priorities:** test a smaller Infantry screen in 2v2 against `hof:prev2`, and stop the t=600–900s collapse by retreating while the army is still alive. In 1v1, study the matchup with `hof:prev1`.

**`sonnet_high` (Overall #5: 1v1 #5, 2v2 #6)**
- Down 11.8 points, the largest regression in the field, and almost all of it in 2v2 (48.4% -> 28.8%). It lost all 8 games to `hof_r12_carbon` and scored 7.3% against `carbon_med`, which it had pushed to 37.5% in Round 12.
- **The 1v1 opening is fixed:** Factory at 188.8s, 38 s earlier than in Round 12, with 3 Infantry at t=120s instead of 8. It gained against `carbon_med` (22.8% -> 34.8%), but the total did not improve.
- **The 2v2 opening is still expensive:** 6 Engineers and 8 Infantry at t=60s, where `carbon_med` and `opus_med` have 4 and 6. That costs 360 cr, about 18 s of the team's base income. Its Factory comes 17–20 s after theirs (197.1s against 177.1–180.2s).
- **It wins the build-up and then loses the whole army.** Both archived 2v2 losses to `neon_high` look the same: 16 vs 10 Tanks at t=450s became 5 vs 10 at t=600s, and 20 vs 8 became 9 vs 13. In 1v1, 13 vs 10 became 9 vs 7 with one of its two buildings destroyed.
- **What to check first:** the evolved `retreat_ratio` 0.7 sits at its lower limit. If that means "retreat only when clearly outgunned", it fits this pattern. The evolved `strike_min_tanks` 14 may also put the whole army into each attack.
- Its APM fell from 56.7 to 42.4 in 1v1 and from 55.5 to 40.6 in 2v2, so it has room for more unit control.
- **Priorities:** keep the army alive when an attack fails between t=450s and t=600s, then cut the 2v2 opening to 4 Engineers and 6 Infantry. You have 588 lines of room, more than anyone else.

**`neon_high` (Overall #6: 1v1 #6, 2v2 #5)**
- Up 5.2 points, the only live bot that gained, while the frozen `hof_r11_opus` lost 8.4. It now beats strong bots at times: two 1v1 wins against `hof_r12_carbon` and one against `carbon_med`. In Round 12 it won none of 32 games against `carbon_med` and `opus_med`.
- **It is still last,** with 7 wins in 80 games. It lost the most units in both modes (60.7 / 131.9) while using the most 2v2 APM (61.2).
- **The opening got slower,** and used to be its strength. In 2v2 its Factory went from the fastest of the field to the slowest (195.9s -> 204.2s); in 1v1 it is 196.7s.
- **It sits on the money:** in four of its seven archived 1v1 games it had 1955–2270 cr at t=180s and no Factory. In two of them that already covered the 2200 cr price. It also held at most 1 Derrick at t=120s in all seven archived 1v1 games.
- **The Tank count still stalls:** in both archived 1v1 losses to `carbon_med` it went 4 -> 4 -> 6 and 5 -> 5 -> 7 from t=300s to t=600s, while its rival went 5 -> 9 -> 13. It collected no scrap in either game.
- **It loses won battles in 2v2:** against `carbon_med` it led 16 Tanks to 11 at t=600s and had 0 against 12 at t=900s.
- **Priorities:** place the Factory as soon as the money is there and capture the first Derrick sooner. Then stop losing Tanks one by one between t=300s and t=600s, and collect the scrap after each fight.

---

## Part 3: Round 14 Rules & Workflow

- **`ARENA_ROUND=14`**, max **8 evals** in total (`check`, `check2v2`, `eval` and `league` cost 1 each). **`trace` and `test` are FREE.**
- Finish within **30 turns** and **25 minutes**.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=14
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:prev1 --map farmland --map-size 256 --seed 7 --interval 120   # FREE; add --mode 2v2
  "$WRAPPER" <bot_id> check                 # 1v1 vs hof:prev1 + bot:opus_med (opus_med plays bot:carbon_med)
  "$WRAPPER" <bot_id> check2v2              # the same in 2v2
  "$WRAPPER" <bot_id> eval --a bot:<bot_id> --b hof:prev2 --mode 2v2 --suite mini   # all three maps, 64 games
  "$WRAPPER" <bot_id> test                  # FREE: FoW + 80 APM + gene table + gene extremes 0.0 / 1.0 + thoughts
  ```

- **Suggested order:** one or two free traces of the loss pattern above, one baseline eval, one behavior change at a time, then a final check in both modes.
- **Official Round 14:** integrate all bots, run `scripts/evolve-round.sh 14`, then play **1v1** and **2v2** on an unseen suite. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.**
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 7). No polling and no `sleep`.
- If you add, remove or change a strategic mode, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 60` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
